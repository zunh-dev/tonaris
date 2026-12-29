use super::*;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt as _;
use tonaris_sync::core::{
    tables::{MAX_ALBUMS, MAX_EXPORTS_PER_HOUR},
    wire::TrashUnitKind,
};

#[derive(Default)]
pub(super) struct Download {
    task: Option<Task<()>>,
    status: Option<String>,
    path: Option<PathBuf>,
}
impl Download {
    pub const fn busy(&self) -> bool {
        self.task.is_some()
    }
}
const DISK: &str = "Couldn’t save the ZIP. Check space and permissions, then try again.";
const FAILED: &str = "Couldn’t download the complete ZIP. Check your connection and try again.";
pub(super) async fn save(api: &Client, path: &Path, progress: impl Fn(u64)) -> Result<(), String> {
    let request = api.request(Method::GET, "/v1/export").map_err(|_| FAILED)?;
    let mut reply = api.execute(request).await.map_err(|_| FAILED)?;
    if reply.status().as_u16() == 429 {
        let seconds = reply
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        return Err(seconds.map_or_else(
            || format!("{MAX_EXPORTS_PER_HOUR} exports per hour. Try again later."),
            |s| {
                format!(
                    "{MAX_EXPORTS_PER_HOUR} exports per hour. Try again in {} min.",
                    s.div_ceil(60)
                )
            },
        ));
    }
    if !reply.status().is_success()
        || reply
            .headers()
            .get("content-type")
            .is_none_or(|v| v != "application/zip")
    {
        return Err(FAILED.into());
    }
    let length = reply.content_length();
    let scratch = tempfile::NamedTempFile::new_in(path.parent().ok_or(DISK)?).map_err(|_| DISK)?;
    let (writer, temp) = scratch.into_parts();
    let mut writer = tokio::fs::File::from_std(writer);
    let mut count = 0_u64;
    let mut tail = vec![];
    while let Some(bytes) = reply.chunk().await.map_err(|_| FAILED)? {
        writer.write_all(&bytes).await.map_err(|_| DISK)?;
        count += u64::try_from(bytes.len()).map_err(|_| FAILED)?;
        // Tonaris produces ZIPs with no archive comment. Keep the final directory
        // footer even on chunked responses with no advertised byte length.
        tail.extend_from_slice(&bytes[bytes.len().saturating_sub(22)..]);
        tail.drain(..tail.len().saturating_sub(22));
        progress(count);
    }
    if tail.len() != 22 || !tail.starts_with(b"PK\x05\x06") || length.is_some_and(|n| n != count) {
        return Err(FAILED.into());
    }
    writer.flush().await.map_err(|_| DISK)?;
    writer.sync_all().await.map_err(|_| DISK)?;
    drop(writer);
    temp.persist(path).map_err(|_| DISK)?;
    Ok(())
}
impl Workspace {
    fn prompt_export(&mut self, cx: &Context<'_, Self>) {
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline && self.settings.download.task.is_none())
        else {
            return;
        };
        let home = std::env::home_dir().unwrap_or_default();
        let today = time::OffsetDateTime::now_utc().date();
        let prompt = cx.prompt_for_new_path(&home, Some(&format!("Tonaris-{today}.zip")));
        self.settings.download.status = Some("Choose where to save your ZIP.".into());
        self.settings.download.path = None;
        self.settings.download.task = Some(cx.spawn(async move |view, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path,
                result => {
                    let _ = view.update(cx, |v, cx| {
                        v.settings.download.task = None;
                        v.settings.download.status = (!matches!(result, Ok(Ok(None))))
                            .then(|| "Couldn’t open the Save dialog.".into());
                        cx.notify();
                    });
                    return;
                }
            };
            let (tx, mut rx) = tokio::sync::watch::channel(0_u64);
            let output = path.clone();
            let job = remote.runtime.spawn(async move {
                save(&remote.api, &output, |bytes| {
                    tx.send_replace(bytes);
                })
                .await
            });
            let _ = view.update(cx, |v, cx| {
                v.settings.download.status = Some("Preparing your export…".into());
                cx.notify();
            });
            while rx.changed().await.is_ok() {
                let size = *rx.borrow_and_update();
                if view
                    .update(cx, |v, cx| {
                        v.settings.download.status =
                            Some(format!("Downloading… {} KiB", size.div_ceil(1024)));
                        cx.notify();
                    })
                    .is_err()
                {
                    job.abort();
                    return;
                }
            }
            let result = job.await.unwrap_or_else(|_| Err(FAILED.into()));
            let _ = view.update(cx, |v, cx| {
                let d = &mut v.settings.download;
                d.task = None;
                d.status = Some(match result {
                    Ok(()) => {
                        d.path = Some(path.clone());
                        format!("Saved {}", path.display())
                    }
                    Err(reason) => reason,
                });
                cx.notify();
            });
        }));
    }
    pub(super) fn export_controls(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let d = &self.settings.download;
        if let Some(msg) = &d.status {
            body = body.child(muted(msg));
        }
        if d.task.is_none() {
            if self.library.demo.is_some() {
                return body.child(muted("Sign in to export your collection."));
            }
            if self.library.offline {
                return body.child(muted("Reconnect to export your collection."));
            }
            let mut buttons =
                line().child(press("export", "Download your data", cx, |v, _, cx| {
                    v.prompt_export(cx);
                }));
            if let Some(path) = d.path.clone() {
                buttons =
                    buttons.child(press("show-zip", "Show in folder", cx, move |_, _, cx| {
                        cx.reveal_path(&path);
                    }));
            }
            body = body.child(buttons);
        }
        body
    }
    pub(super) fn data_view(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let active = self
            .catalog
            .items
            .get("root")
            .and_then(|i| i.count)
            .unwrap_or_default();
        let trash = self
            .catalog
            .trash
            .iter()
            .filter(|u| u.kind == TrashUnitKind::Album)
            .count();
        let fraction = |n: usize| {
            gpui_kit::relative(
                f32::from(u16::try_from(n).unwrap_or(u16::MAX))
                    / f32::from(u16::try_from(MAX_ALBUMS).unwrap_or(u16::MAX)),
            )
        };
        body=body.child(title(format!("{} of {MAX_ALBUMS} albums · {trash} in Trash",active+trash)))
            .child(div().h(px(6.)).rounded_md().overflow_hidden().flex().bg(rgb(style::BG_SELECTED))
                .child(div().h_full().bg(rgb(style::FG_SECONDARY)).w(fraction(active)))
                .child(div().h_full().bg(rgb(style::WARNING)).w(fraction(trash))))
            .child(title("Export your collection"))
            .child(muted("One ZIP contains an offline viewer, a Markdown outline, JSON with its schema and a README. It includes your saved albums, links, lists, folders, custom fields, Unsorted and Trash."))
            .child(muted(format!("Shared with me, invitations, account details and sign-in information stay out. Finish syncing pending edits before exporting. You can download {MAX_EXPORTS_PER_HOUR} times an hour.")));
        self.export_controls(body, cx)
    }
    pub(in crate::workspace) fn export_status(&self) -> Option<Div> {
        self.settings
            .download
            .status
            .as_ref()
            .map(|s| muted(format!("Export · {s}")))
    }
}
