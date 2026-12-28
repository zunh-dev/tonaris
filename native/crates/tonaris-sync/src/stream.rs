use crate::{
    Access, Status,
    transport::{SILENCE, Worker, backoff},
};
use anyhow::{Context, Result, bail, ensure};
use futures_util::TryStreamExt;
use reqwest::{Method, Response, StatusCode};
use std::{io, time::Duration};
use tokio::time::{sleep, timeout};
use tokio_util::io::{StreamReader, SyncIoBridge};
use tonaris_core::wire::{Change, SharedInvalidate, SharedSnapshot, StreamLive, StreamReset};

#[derive(Debug, Default)]
struct Decoder {
    partial: Vec<u8>,
    event: String,
    data: String,
    cr: bool,
}
impl Decoder {
    // Only decode complete lines. CRLF and multi-byte characters can span chunks.
    fn push(&mut self, chunk: &[u8]) -> Result<Vec<(String, String)>> {
        let mut events = Vec::new();
        for &byte in chunk {
            if self.cr && byte == b'\n' {
                self.cr = false;
                continue;
            }
            self.cr = byte == b'\r';
            if !matches!(byte, b'\r' | b'\n') {
                self.partial.push(byte);
                ensure!(
                    self.partial.len() + self.data.len() <= 16 * 1024 * 1024,
                    "oversized event"
                );
                continue;
            }
            let line = std::str::from_utf8(&self.partial)?;
            if line.is_empty() {
                if !self.data.is_empty() {
                    self.data.pop();
                    events.push((
                        std::mem::take(&mut self.event),
                        std::mem::take(&mut self.data),
                    ));
                }
                self.event.clear();
            } else {
                let (name, value) = line.split_once(':').unwrap_or((line, ""));
                let value = value.strip_prefix(' ').unwrap_or(value);
                match name {
                    "event" => self.event = value.to_owned(),
                    "data" => {
                        self.data.push_str(value);
                        self.data.push('\n');
                    }
                    _ => (),
                }
            }
            self.partial.clear();
        }
        Ok(events)
    }
}

async fn get(worker: &Worker, path: &str, sse: bool) -> Result<Response> {
    let request = worker.api.request(Method::GET, path)?;
    let request = if sse {
        request.header("Accept", "text/event-stream")
    } else {
        request.timeout(SILENCE)
    };
    let response = timeout(SILENCE, worker.api.execute(request)).await??;
    worker.response(response).await
}

async fn bootstrap(worker: &Worker) -> Result<()> {
    let response = get(worker, "/v1/sync/bootstrap", false)
        .await?
        .error_for_status()?;
    let stream = response.bytes_stream().map_err(io::Error::other);
    let reader = SyncIoBridge::new(StreamReader::new(stream));
    worker.run(move |store| store.bootstrap(reader)).await
}

async fn commit(worker: &Worker, buffer: &mut Vec<Change>) -> Result<()> {
    if !buffer.is_empty() {
        let changes = std::mem::take(buffer);
        worker.run(move |store| store.apply(&changes)).await?;
    }
    Ok(())
}

async fn owned(worker: &Worker) -> Result<()> {
    if worker.updates.borrow().seq.is_none() {
        bootstrap(worker).await?;
    }
    let mut seq = worker.updates.borrow().seq.context("missing cursor")?;
    let mut response = get(worker, &format!("/v1/sync/stream?after={seq}"), true)
        .await?
        .error_for_status()?;
    let mut decoder = Decoder::default();
    let mut buffer = Vec::new();
    let mut live = false;
    loop {
        let chunk = timeout(SILENCE, response.chunk()).await;
        let data = match chunk {
            Ok(Ok(Some(bytes))) => bytes,
            end => {
                commit(worker, &mut buffer).await?;
                end??;
                return Ok(());
            }
        };
        for (event, data) in decoder.push(&data)? {
            match event.as_str() {
                "change" => {
                    let change: Change = serde_json::from_str(&data)?;
                    if change.seq <= seq {
                        continue;
                    }
                    if seq.checked_add(1) != Some(change.seq) {
                        commit(worker, &mut buffer).await?;
                        bail!("missing change");
                    }
                    seq = change.seq;
                    buffer.push(change);
                }
                "reset" => {
                    let _: StreamReset = serde_json::from_str(&data)?;
                    worker.run(|store| store.reset(false)).await?;
                    return Ok(());
                }
                "live" => {
                    let reached: StreamLive = serde_json::from_str(&data)?;
                    ensure!(reached.seq == seq, "incomplete replay");
                    commit(worker, &mut buffer).await?;
                    worker.status(Status::Live).await?;
                    live = true;
                }
                _ => (),
            }
        }
        if live {
            commit(worker, &mut buffer).await?;
        } else if !buffer.is_empty() {
            worker.status(Status::CatchingUp(buffer.len())).await?;
        }
    }
}

async fn available(worker: &Worker, response: Response) -> Result<Response> {
    if response.status() == StatusCode::NOT_FOUND {
        worker.run(|store| store.reset(true)).await?;
        worker.status(Status::Stopped).await?;
        worker.stop.cancel();
        bail!("share unavailable");
    }
    Ok(response.error_for_status()?)
}

async fn read_share(worker: &Worker, path: &str) -> Result<()> {
    let response = available(worker, get(worker, path, false).await?).await?;
    let snapshot: SharedSnapshot = response.json().await?;
    worker.run(move |store| store.shared(&snapshot)).await
}

async fn shared(worker: &Worker, root: &str) -> Result<()> {
    let path = format!("/v1/shared/{root}");
    // Subscribe before reading so a change during the read cannot be lost.
    let mut response =
        available(worker, get(worker, &format!("{path}/stream"), true).await?).await?;
    read_share(worker, &path).await?;
    worker.status(Status::Live).await?;
    let mut decoder = Decoder::default();
    let mut updates = worker.updates.clone();
    loop {
        // A successful HTTP answer can arrive without a matching notification.
        // Leave the silence timer running while we reconcile that position.
        let chunk = timeout(SILENCE, response.chunk());
        tokio::pin!(chunk);
        let bytes = loop {
            tokio::select! {
                result=&mut chunk=>break result??,
                result=async {
                    updates.wait_for(|s|s.awaiting.zip(s.seq).is_some_and(|(target,seq)|target>seq)).await.map(|_|())
                }=>{
                    result?;
                    sleep(Duration::from_millis(150)).await;
                    read_share(worker,&path).await?;
                }
            }
        };
        let Some(bytes) = bytes else {
            break;
        };
        let mut changed = false;
        for (event, data) in decoder.push(&bytes)? {
            if event == "shared-invalidate" {
                let notice: SharedInvalidate = serde_json::from_str(&data)?;
                changed |= notice.root_id == root;
            }
        }
        if changed {
            read_share(worker, &path).await?;
        }
    }
    Ok(())
}

pub async fn follow(worker: Worker) {
    let mut attempt = 0;
    let _ = worker.status(Status::Connecting).await;
    loop {
        let connection = async {
            if let Some(id) = &worker.share {
                shared(&worker, id).await
            } else {
                owned(&worker).await
            }
        };
        let outcome = tokio::select! {
            ()=worker.stop.cancelled()=>return,
            result=connection=>result,
        };
        if worker.stop.is_cancelled() {
            return;
        }
        if worker.share.is_some() && worker.updates.borrow().access != Access::Lost {
            let _ = worker.run(|store| store.reset(false)).await;
        }
        if worker.updates.borrow().status == Status::Live {
            attempt = 0;
        }
        let _ = worker.status(Status::Reconnecting).await;
        if outcome.is_err() {
            tokio::select! {
                ()=worker.stop.cancelled()=>return,
                ()=sleep(backoff(attempt))=>()
            }
            attempt = attempt.saturating_add(1);
        } else {
            attempt = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_inside_lines_and_codepoints() -> Result<()> {
        let mut decoder = Decoder::default();
        let mut frames = Vec::new();
        for byte in ": hi\r\nevent: change\r\ndata: Álbum\r\ndata: two\r\n\r\n".as_bytes() {
            frames.extend(decoder.push(&[*byte])?);
        }
        assert_eq!(frames, vec![("change".into(), "Álbum\ntwo".into())]);
        Ok(())
    }
}
