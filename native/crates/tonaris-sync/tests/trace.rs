use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::sync::Arc;
use std::{fmt::Write as _, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tonaris_core::wire::{KnownOutcome, Mutation, Outcome};
use tonaris_sync::{Artwork, Client, Paths, Session, Stage, Status, Store};

async fn request(listener: &TcpListener, path: &str, auth: bool) -> Result<(TcpStream, Vec<u8>)> {
    let (stream, _) = timeout(Duration::from_secs(5), listener.accept()).await??;
    let mut reader = BufReader::new(stream);
    let mut headers = String::new();
    while !headers.ends_with("\r\n\r\n") {
        ensure!(
            reader.read_line(&mut headers).await? > 0,
            "incomplete request"
        );
    }
    assert_eq!(headers.split_whitespace().nth(1), Some(path));
    let lower = headers.to_ascii_lowercase();
    assert_eq!(lower.contains("authorization: bearer test"), auth);
    let len = lower
        .lines()
        .find_map(|s| s.strip_prefix("content-length: "))
        .unwrap_or("0")
        .parse()?;
    let mut body = vec![0; len];
    reader.read_exact(&mut body).await?;
    Ok((reader.into_inner(), body))
}
async fn reply(socket: &mut TcpStream, status: u64, mime: &str, data: &str) -> Result<()> {
    let response = format!(
        "HTTP/1.1 {status} Answer\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n{data}",
        data.len()
    );
    socket.write_all(response.as_bytes()).await?;
    Ok(())
}
fn session(listener: &TcpListener, dir: &tempfile::TempDir) -> Result<Session> {
    let url = format!("http://{}", listener.local_addr()?);
    let paths = Paths::at(dir.path(), &dir.path().join("cache"), &url, "person")?;
    Session::start(Client::new(&url, "test".into())?, Store::open(paths, None)?)
}

async fn replay(listener: &TcpListener, session: &Session, trace: &Value) -> Result<TcpStream> {
    let mut titles = Vec::new();
    let mut snapshots = trace["snapshots"].as_array().context("snapshots")?.iter();
    let mut bootstrap = true;
    for step in trace["streams"].as_array().context("streams")? {
        if bootstrap {
            let (mut socket, _) = request(listener, "/v1/sync/bootstrap", true).await?;
            reply(
                &mut socket,
                200,
                "application/json",
                &snapshots
                    .next()
                    .context("unexpected bootstrap")?
                    .to_string(),
            )
            .await?;
        }
        let path = format!("/v1/sync/stream?after={}", step["after"]);
        let (mut socket, _) = request(listener, &path, true).await?;
        let title = session.snapshot().all("album")?[0]["title"].clone();
        if titles.last() != Some(&title) {
            titles.push(title);
        }
        let mut frames = String::new();
        for change in step["changes"].as_array().context("changes")? {
            write!(
                frames,
                "id: {}\nevent: change\ndata: {change}\n\n",
                change["seq"]
            )?;
        }
        if let Some(payload) = step.get("payload") {
            write!(
                frames,
                "event: {}\ndata: {payload}\n\n",
                step["end"].as_str().context("end")?
            )?;
        }
        bootstrap = step["end"] == "reset";
        if step["end"] == "live" {
            socket
                .write_all(
                    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n{frames}")
                        .as_bytes(),
                )
                .await?;
            let mut updates = session.subscribe();
            timeout(
                Duration::from_secs(3),
                updates.wait_for(|s| s.status == Status::Live),
            )
            .await??;
            titles.push(session.snapshot().all("album")?[0]["title"].clone());
            assert_eq!(json!(titles), trace["expected"]["titles"]);
            assert_eq!(json!(session.snapshot().seq), trace["expected"]["seq"]);
            assert!(snapshots.next().is_none());
            return Ok(socket);
        }
        reply(&mut socket, 200, "text/event-stream", &frames).await?;
    }
    anyhow::bail!("no live frame")
}

#[tokio::test]
async fn portable_sync_trace() -> Result<()> {
    let trace: Value = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/sync.json"
    ))?;
    let dir = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let client = session(&listener, &dir)?;
    let _stream = replay(&listener, &client, &trace).await?;
    let mut answers = Vec::new();
    for write in trace["writes"].as_array().context("writes")? {
        let mutation: Mutation = serde_json::from_value(write["mutation"].clone())?;
        let id = mutation.mutation_id.clone();
        client
            .local(move |store| store.enqueue(&[mutation]))
            .await?;
        for response in write["responses"].as_array().context("answers")? {
            let (mut socket, body) = request(&listener, "/v1/mutations", true).await?;
            assert_eq!(serde_json::from_slice::<Value>(&body)?, write["mutation"]);
            let status = response["status"].as_u64().context("status")?;
            if status == 0 {
                drop(socket);
            } else {
                reply(
                    &mut socket,
                    status,
                    "application/json",
                    &response["body"].to_string(),
                )
                .await?;
            }
            let mut updates = client.subscribe();
            timeout(
                Duration::from_secs(3),
                updates.wait_for(|s| {
                    s.saves().is_ok_and(|rows| {
                        rows.iter().any(|r| {
                            r.mutation.mutation_id == id
                                && r.stage != Stage::Pending
                                && (status == 0 || r.stage != Stage::Unconfirmed)
                        })
                    })
                }),
            )
            .await??;
            let save = client.snapshot().saves()?.pop().context("missing save")?;
            answers.push(match save.outcome {
                None if save.stage == Stage::Unconfirmed => "unconfirmed".to_owned(),
                Some(Outcome::Known(KnownOutcome::Conflict(c))) => format!(
                    "conflict:{}:{}",
                    c.conflicts[0].current.as_str().context("current")?,
                    c.conflicts[0].attempted.as_str().context("attempt")?
                ),
                Some(Outcome::Known(KnownOutcome::Failed(f))) => format!(
                    "failed:{}:{}",
                    f.local_code().as_str(),
                    f.problem.detail.as_deref().context("detail")?
                ),
                _ => anyhow::bail!("unexpected answer"),
            });
        }
    }
    assert_eq!(json!(answers), trace["expected"]["answers"]);
    client.stop().await;
    Ok(())
}

#[tokio::test]
async fn signed_images_share_a_request_and_evict_oldest() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let paths = Paths::at(dir.path(), &dir.path().join("cache"), &url, "person")?;
    let cache = Artwork::new(Client::new(&url, "test".into())?, &paths, 4)?;
    let signature = "0000000000000000000000";
    let source = &listener;
    let serve = |suffix: &'static str, content: &'static str| async move {
        let path = format!("/img/{signature}/{suffix}");
        let (mut socket, _) = request(source, &path, false).await?;
        reply(&mut socket, 200, "image/webp", content).await
    };
    let (a, b, ()) = tokio::try_join!(
        cache.get(signature, "a"),
        cache.get(signature, "a"),
        serve("YQ", "data")
    )?;
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(&*cache.get(signature, "a").await?, b"data");
    let (_, ()) = tokio::try_join!(cache.get(signature, "b"), serve("Yg", "next"))?;
    let (fresh, ()) = tokio::try_join!(cache.get(signature, "a"), serve("YQ", "back"))?;
    assert_eq!(&*fresh, b"back");
    assert!(cache.get("../", "test").await.is_err());
    Ok(())
}
