use super::{
    Workspace,
    capture::id,
    controls::{action, block, column, line, muted, title},
};
use crate::{
    backend::{self, ReplyError},
    style,
};
use gpui_kit::TestSupportExt as _;
use gpui_kit::{Div, Task, div, prelude::*, px, rgb};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use tonaris_sync::core::{
    tables::MAX_BATCH_ITEMS,
    wire::{History, HistoryItemsItem as Change, Organization},
};

#[derive(Default)]
pub(super) struct Model {
    rows: Vec<Change>,
    next: Option<u64>,
    past: bool,
    shown: usize,
    organization: Option<Organization>,
    open: bool,
    checked: BTreeSet<u64>,
    preview: bool,
    loading: Option<Task<()>>,
    sending: Option<Task<()>>,
    attempt: Option<Value>,
    error: Option<String>,
    outcomes: Vec<(bool, String)>,
}
#[derive(Deserialize)]
struct Answer {
    seq: u64,
    saved: bool,
    message: String,
}
impl Model {
    pub fn restore(copy: &tonaris_sync::CollectionSnapshot) -> Self {
        let attempt = copy
            .interrupted()
            .unwrap_or_default()
            .into_iter()
            .find(|d| d.name == "history.undo")
            .map(|d| d.input);
        Self {
            error: attempt.as_ref().map(|_| {
                "An undo is still unconfirmed. Retry to check the original request.".into()
            }),
            preview: attempt.is_some(),
            attempt,
            ..Self::default()
        }
    }
    const fn locked(&self) -> bool {
        self.sending.is_some() || self.attempt.is_some() || self.loading.is_some()
    }
    fn toggle(&mut self, seq: u64) {
        if self.locked() || self.preview {
            return;
        }
        if self.checked.remove(&seq) {
            return;
        }
        if !self.eligible(seq) || self.checked.len() >= MAX_BATCH_ITEMS {
            return;
        }
        self.checked.insert(seq);
    }
    fn eligible(&self, seq: u64) -> bool {
        let Some(row) = self.rows.iter().find(|r| r.seq == seq) else {
            return false;
        };
        row.reason.is_none() && self.selected().all(|other| other.batch == row.batch)
    }
    fn selected(&self) -> impl Iterator<Item = &Change> {
        self.rows.iter().filter(|r| self.checked.contains(&r.seq))
    }
    fn request(&self) -> Option<Value> {
        if self.checked.is_empty() || self.checked.len() > MAX_BATCH_ITEMS {
            return None;
        }
        let first = self.selected().next()?;
        let mut selected = vec![];
        for row in self.selected() {
            if row.batch != first.batch || row.reason.is_some() {
                return None;
            }
            selected.push(json!({"seq":row.seq,"target":row.target}));
        }
        let key = id().ok()?;
        (self.checked.len() == selected.len())
            .then(|| json!({"mutationId":key,"batch":first.batch,"selected":selected}))
    }
    fn done(&mut self, answers: Vec<Answer>) {
        self.outcomes = answers
            .into_iter()
            .map(|a| {
                let label = self
                    .rows
                    .iter()
                    .find(|r| r.seq == a.seq)
                    .map(|r| r.target.as_str())
                    .or_else(|| {
                        self.attempt.as_ref()?["selected"]
                            .as_array()?
                            .iter()
                            .find(|r| r["seq"] == a.seq)?["target"]
                            .as_str()
                    })
                    .unwrap_or("Item");
                (a.saved, format!("{label} · {}", a.message))
            })
            .collect();
        self.attempt = None;
        self.checked.clear();
        self.preview = false;
    }
}
async fn record(
    tx: &tokio::sync::mpsc::UnboundedSender<crate::startup::Action>,
    body: &Value,
    done: bool,
) -> Result<(), ReplyError> {
    let (reply, mut status) = tokio::sync::mpsc::unbounded_channel();
    tx.send(crate::startup::Action::RecordUndo(
        body.clone(),
        done,
        reply,
    ))
    .map_err(|_| ReplyError::Unconfirmed)?;
    if status.recv().await == Some(true) {
        Ok(())
    } else {
        Err(ReplyError::Unconfirmed)
    }
}
enum Content {
    Recent(History),
    Past(Organization),
}
fn date(iso: &str) -> String {
    iso.get(..16).map_or_else(
        || iso.to_owned(),
        |s| format!("{} UTC", s.replace('T', " ")),
    )
}
impl Workspace {
    pub(super) fn check_history(&mut self, cx: &Context<'_, Self>) {
        let enabled = self.nav.current.id == "history"
            && !self.library.offline
            && self.library.artwork.is_some();
        if !enabled {
            self.history.open = false;
            self.history.loading = None;
        } else if !self.history.open {
            self.history.open = true;
            if !self.history.locked() {
                self.load_history(self.history.past, None, cx);
            }
        }
    }
    fn load_history(&mut self, past: bool, before: Option<u64>, cx: &Context<'_, Self>) {
        if self.history.locked() {
            return;
        }
        let Some(remote) = self.library.artwork.clone() else {
            return;
        };
        let m = &mut self.history;
        if before.is_none() {
            m.preview = false;
            m.checked.clear();
            m.rows.clear();
            m.next = None;
            m.organization = None;
        }
        m.past = past;
        m.shown = 100;
        m.error = None;
        let job = remote.runtime.spawn(async move {
            if past {
                backend::read(&remote.api, "/v1/history/organization")
                    .await
                    .map(Content::Past)
            } else {
                let path = before.map_or_else(
                    || "/v1/history".to_owned(),
                    |seq| format!("/v1/history?before={seq}"),
                );
                backend::read(&remote.api, &path).await.map(Content::Recent)
            }
        });
        m.loading = Some(cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |v, cx| {
                let model = &mut v.history;
                model.loading = None;
                match result {
                    Ok(Ok(Content::Past(value))) => model.organization = Some(value),
                    Ok(Ok(Content::Recent(page))) => {
                        model.next = page.next;
                        let mut seen = model.rows.iter().map(|r| r.seq).collect::<HashSet<_>>();
                        model
                            .rows
                            .extend(page.items.into_iter().filter(|r| seen.insert(r.seq)));
                    }
                    _ => {
                        model.error = Some(
                            "Couldn’t load history. Check your connection and try again.".into(),
                        );
                    }
                }
                cx.notify();
            });
        }));
    }
    fn undo_history(&mut self, cx: &mut Context<'_, Self>) {
        let m = &mut self.history;
        if !m.preview || m.sending.is_some() || self.library.offline {
            return;
        }
        let Some(remote) = self.library.artwork.clone() else {
            return;
        };
        let Some(body) = m.attempt.clone().or_else(|| m.request()) else {
            return;
        };
        m.attempt = Some(body.clone());
        m.error = None;
        m.outcomes.clear();
        let tx = self.actions.clone();
        let reply = remote.runtime.spawn(async move {
            record(&tx, &body, false).await?;
            let result = backend::post::<Vec<Answer>>(&remote.api, "/v1/history/undo", &body).await;
            if !matches!(result, Err(ReplyError::Unconfirmed)) {
                record(&tx, &body, true).await?;
            }
            result
        });
        m.sending = Some(cx.spawn(async move |view, cx| {
            let result = reply.await;
            let _ = view.update(cx, |v, cx| {
                v.history.sending = None;
                match result {
                    Ok(Ok(items)) => {
                        v.history.done(items);
                        if v.nav.current.id == "history" {
                            v.load_history(false, None, cx);
                        }
                    }
                    Ok(Err(ReplyError::Refused(reason))) => {
                        v.history.error = Some(reason);
                        v.history.attempt = None;
                        v.history.preview = false;
                    }
                    _ => {
                        v.history.error = Some(
                            "Couldn’t confirm the result. Retry to check the same changes.".into(),
                        );
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn history_tabs(&self, cx: &Context<'_, Self>) -> Div {
        let m = &self.history;
        let choices = super::controls::tabs(
            "history-range",
            &["Recent changes", "24 hours ago"],
            usize::from(m.past),
            cx,
            |v, index, cx| {
                let past = index == 1;
                if v.history.past != past {
                    v.load_history(past, None, cx);
                }
            },
        );
        let mut tabs = line().child(choices).child(div().flex_1());
        if !m.locked() {
            tabs = tabs.child(
                action("Refresh history", "Refresh")
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.load_history(v.history.past, None, cx);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        tabs
    }
    fn organization(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let m = &self.history;
        if let Some(org) = &m.organization {
            body = body.child(muted(format!("Folders and lists · {}", date(&org.at))));
            if org.partial {
                body = body.child(muted(
                    "There are gaps in this snapshot. Some paths or sizes may be missing.",
                ));
            }
            if org.items.is_empty() {
                body = body.child(muted("No folders or lists at this time."));
            }
            if org.items.len() > m.shown {
                body = body.child(
                    action("More folders", "Show 100 more")
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.history.shown += 100;
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            for entry in org.items.iter().take(m.shown) {
                let n = entry.count.map_or_else(
                    || "Folder".to_owned(),
                    |n| format!("{n} album{}", if n == 1 { "" } else { "s" }),
                );
                body = body.child(
                    line()
                        .child(div().flex_1().child(entry.path.clone()))
                        .child(muted(n)),
                );
            }
        }

        body
    }
    pub(super) fn history_page(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        if self.library.demo.is_some() {
            return body.child(muted(
                "Sign in to see your saved changes. Demo changes last for this session.",
            ));
        }
        if self.library.offline || !self.history.open {
            return body.child(muted("Reconnect to see your collection history."));
        }
        let m = &self.history;
        body = body.max_w(px(840.)).child(self.history_tabs(cx));
        if let Some(error) = &m.error {
            body = body.child(muted(error));
        }
        if m.past {
            body = self.organization(body, cx);
        } else {
            for (saved, text) in &m.outcomes {
                body = body.child(
                    line()
                        .child(muted(if *saved { "Saved" } else { "Skipped" }))
                        .child(title(text)),
                );
            }
            if m.preview {
                return self.undo_preview(body, cx);
            }
            body = body.child(muted(
                "Last 30 days · Select changes from one batch. Undo preserves later edits.",
            ));
            if !m.checked.is_empty() {
                body = body.child(
                    action("Review undo", format!("Review undo · {}", m.checked.len()))
                        .on_click(cx.listener(|v, _, _, cx| {
                            if !v.history.locked() {
                                v.history.preview = true;
                                v.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
                                cx.notify();
                            }
                        }))
                        .test_support(),
                );
            }
            if m.rows.is_empty() && m.loading.is_none() && m.error.is_none() {
                body = body.child(muted("No recent changes."));
            }
            let active = m.selected().next().map(|r| &r.batch);
            let mut groups = HashMap::<_, Vec<&Change>>::new();
            for entry in &m.rows {
                groups.entry(&entry.batch).or_default().push(entry);
            }
            for entry in &m.rows {
                let Some(rows) = groups.remove(&entry.batch) else {
                    continue;
                };
                let mut group = block().child(muted(date(&entry.at)));
                for r in rows {
                    let enabled = active.is_none_or(|key| key == &r.batch) && r.reason.is_none();
                    group = group.child(self.history_row(r, enabled, cx));
                }
                body = body.child(group);
            }
            if let Some(seq) = m.next
                && !m.locked()
            {
                body = body.child(
                    action("More history", "Load older changes")
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.load_history(false, Some(seq), cx);
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
        }
        if m.loading.is_some() {
            body = body.child(muted("Loading…"));
        }
        body
    }
    fn history_row(&self, row: &Change, enabled: bool, cx: &Context<'_, Self>) -> Div {
        let seq = row.seq;
        let selected = self.history.checked.contains(&seq);
        let mut copy = column().flex_1().child(title(&row.target));
        for change in &row.details {
            copy = copy.child(muted(change));
        }
        if let Some(reason) = &row.reason {
            copy = copy.child(muted(reason));
        }
        let mut entry = line().items_start();
        if !self.history.preview && enabled && !self.history.locked() {
            entry = entry.child(
                div()
                    .id(format!("select-{seq}"))
                    .role(gpui_kit::Role::Button)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(28.))
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .rounded_md()
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .child(super::controls::checkmark(selected))
                    .aria_label(format!("Undo {}", row.target))
                    .aria_selected(selected)
                    .w(px(25.))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.history.toggle(seq);
                        cx.notify();
                    }))
                    .test_support(),
            );
        } else if !self.history.preview {
            entry = entry.child(div().w(px(25.)));
        }
        entry.child(copy)
    }
    fn undo_preview(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        body = body.child(title("Undo selected changes?")).child(muted(
            "Tonaris will skip changes that can no longer be undone.",
        ));
        for row in self.history.selected() {
            body = body.child(self.history_row(row, false, cx));
        }
        if self.history.checked.is_empty()
            && let Some(request) = &self.history.attempt
        {
            for target in request["selected"].as_array().into_iter().flatten() {
                body = body.child(title(target["target"].as_str().unwrap_or("Item")));
            }
        }
        if self.history.sending.is_some() {
            return body.child(muted("Checking changes…"));
        }
        let retry = self.history.attempt.is_some();
        let mut bar = line();
        if !retry {
            bar = bar.child(
                action("Cancel undo", "Cancel")
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.history.preview = false;
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        body.child(
            bar.child(
                action(
                    "Undo selected",
                    if retry { "Retry undo" } else { "Undo selected" },
                )
                .on_click(cx.listener(|v, _, _, cx| v.undo_history(cx)))
                .test_support(),
            ),
        )
    }
}

#[cfg(test)]
pub(super) async fn live(
    session: &tonaris_sync::Session,
    reader: &tonaris_sync::Session,
    api: &tonaris_sync::Client,
    album: &str,
    other: &str,
) -> anyhow::Result<()> {
    use super::{page::edit, tests::commit};
    use anyhow::Context as _;
    let row = session
        .snapshot()
        .record::<Value>("album", album)?
        .context("missing album")?;
    let original = session
        .snapshot()
        .record::<Value>("album", other)?
        .context("other album")?;
    let edits = vec![
        edit(
            "album.update",
            json!({"id":other,"title":"Recorded in history"}),
            json!({"title":original["title"]}),
        )
        .context("title")?,
        edit(
            "album.describe",
            json!({"id":album,"description":"History changes"}),
            json!({"description":row["description"]}),
        )
        .context("notes")?,
    ];
    commit(session, reader, edits).await?;
    let history: History = backend::read(api, "/v1/history").await?;
    let mut model = Model {
        rows: history.items,
        ..Model::default()
    };
    let selected = model.rows.iter().take(2).map(|r| r.seq).collect::<Vec<_>>();
    for seq in selected {
        model.toggle(seq);
    }
    assert_eq!(
        model.checked.len(),
        2,
        "{:?}",
        model.rows.iter().take(2).collect::<Vec<_>>()
    );
    let body = model.request().context("undo selection")?;
    let conflict = edit(
        "album.describe",
        json!({"id":album,"description":"Later edit"}),
        json!({"description":"History changes"}),
    )
    .context("edit")?;
    commit(reader, session, vec![conflict]).await?;
    let dir = tempfile::tempdir()?;
    let disk = tonaris_sync::Paths::at(dir.path(), dir.path(), "https://history.test", "local")?;
    let mut body = body;
    for pass in 0..2 {
        let saved = tonaris_sync::Store::open(disk.clone(), None)?;
        if pass == 1 {
            let recovered = Model::restore(&saved.snapshot());
            assert!(recovered.preview);
            let restored = recovered.attempt.context("lost undo")?;
            assert_eq!(restored, body);
            body = restored;
        }
        saved.record_undo(&body, false)?;
        let results = backend::post::<Vec<Answer>>(api, "/v1/history/undo", &body)
            .await
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        if pass == 1 {
            saved.record_undo(&body, true)?;
        }
        assert_eq!(results.len(), 2);
        assert_eq!(results.iter().filter(|a| a.saved).count(), 1);
    }
    let history: History = backend::read(api, "/v1/history").await?;
    let entry = history.items.first().context("undo receipt")?;
    reader.await_seq(entry.seq).await?;
    let latest = reader
        .snapshot()
        .record::<Value>("album", album)?
        .context("undo")?;
    assert_eq!(
        reader
            .snapshot()
            .record::<Value>("album", other)?
            .context("restored title")?["title"],
        original["title"]
    );
    assert_eq!(latest["description"], "Later edit");
    let _: Organization = backend::read(api, "/v1/history/organization").await?;
    let _: History = backend::read(api, &format!("/v1/history?before={}", entry.seq)).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, test::TestWindowExt as _};
    #[gpui_kit::test]
    fn native_history(cx: &mut TestAppContext) {
        let run = exercise(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = super::super::tests::demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |v, cx| v.go("history", w, cx));
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |v, cx| {
                v.library.demo = None;
                v.history.open = true;
                v.history.rows = (1..=4)
                    .map(|seq| Change {
                        batch: if seq == 3 { "b" } else { "a" }.into(),
                        seq,
                        at: "2026-01-02T03:04:05Z".into(),
                        details: vec!["Changed".into()],
                        target: format!("Album {seq}"),
                        reason: (seq == 4).then(|| "Later edit".into()),
                    })
                    .collect();
                cx.notify();
            });
            w.render_frame(cx);
            w.click("select-1", cx);
            w.render_frame(cx);
            assert!(w.find_all("select-3").is_empty() && w.find_all("select-4").is_empty());
            w.click("select-2", cx);
            w.render_frame(cx);
            w.click("Review undo", cx);
            w.render_frame(cx);
            assert_eq!(w.find_all("Undo selected").len(), 1);
            let request = shell.read(cx).history.request().unwrap_or_default();
            assert_eq!(request["batch"], "a");
            assert_eq!(
                request["selected"],
                json!([{"seq":1,"target":"Album 1"},{"seq":2,"target":"Album 2"}])
            );
            assert!(
                request["mutationId"]
                    .as_str()
                    .is_some_and(|s| s.as_bytes().get(14) == Some(&b'7'))
            );
            w.click("Cancel undo", cx);
            assert!(!shell.read(cx).history.preview);
        })?;
        Ok(())
    }
}
