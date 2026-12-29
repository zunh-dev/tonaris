//! Activity is a projection of durable reports. Choices always identify the original attempt.
use super::{
    Dialog, Workspace,
    controls::{action, block, line, muted, title},
};
use crate::{startup::Action, style};
use gpui_kit::TestSupportExt as _;
use gpui_kit::{Div, Task, Window, div, prelude::*, px, rgb};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    time::{Duration, Instant},
};
use tonaris_sync::{CollectionSnapshot, Comparison, Resolution, Save, Stage};

#[derive(Default)]
pub(super) struct Activity {
    queue: Queue,
    pub review: Option<(String, Option<Comparison>)>,
    pending: HashMap<String, Instant>,
    recent: HashMap<String, Instant>,
    decision: Option<Task<()>>,
    notice: Option<&'static str>,
    pub(super) announcement: String,
    expanded: HashSet<String>,
    visible: HashMap<String, usize>,
}
#[derive(Default)]
pub(super) struct Queue {
    groups: BTreeMap<String, Vec<Attempt>>,
    markers: HashMap<String, (Stage, String)>,
    changed: HashSet<String>,
}
struct Attempt {
    id: String,
    stage: Stage,
    name: String,
    what: String,
    data: Value,
    answer: Value,
    compare: Option<Comparison>,
    prerequisite: Option<String>,
    share: Option<String>,
    retryable: bool,
    names: HashMap<String, String>,
}
fn text(value: &Value) -> String {
    match value {
        Value::Null => "Empty".into(),
        Value::String(s) if s.is_empty() => "Empty".into(),
        Value::String(s) => s.clone(),
        Value::Array(values) => values.iter().map(text).collect::<Vec<_>>().join(", "),
        _ => value.to_string(),
    }
}
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Review,
    Failed,
    Skipped,
    Unconfirmed,
    Pending,
    Completed,
}
impl Group {
    const fn label(self) -> &'static str {
        match self {
            Self::Review => "need you",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Unconfirmed => "unconfirmed",
            Self::Pending => "pending",
            Self::Completed => "completed",
        }
    }
}
const fn state(stage: Stage) -> (Group, &'static str, u32) {
    match stage {
        Stage::Conflict => (Group::Review, "Conflict", style::WARNING),
        Stage::NeedsInput | Stage::NeedsApproval => (Group::Review, "Needs you", style::WARNING),
        Stage::Failed => (Group::Failed, "Failed", style::DANGER),
        Stage::Skipped => (Group::Skipped, "Skipped", style::FG_TERTIARY),
        Stage::Unconfirmed => (Group::Unconfirmed, "Unconfirmed", style::WARNING),
        Stage::Pending | Stage::Waiting => (Group::Pending, "Pending", style::INFO),
        Stage::Confirmed => (Group::Completed, "Completed", style::SUCCESS),
    }
}
fn caption(key: &str) -> String {
    match key {
        "artistCredit" => "Artist".into(),
        "originalYear" => "Original year".into(),
        "recordingYearStart" => "Recording year".into(),
        "recordingYearEnd" => "Ending year".into(),
        "releaseType" => "Release type".into(),
        "isLive" => "Live".into(),
        "artworkUrl" => "Cover image".into(),
        "parentId" => "Parent folder".into(),
        "keys" => "Positions".into(),
        "url" => "URL".into(),
        _ => {
            let mut s = String::new();
            for c in key.chars() {
                if s.is_empty() {
                    s.extend(c.to_uppercase());
                } else if c.is_uppercase() {
                    s.push(' ');
                    s.extend(c.to_lowercase());
                } else {
                    s.push(c);
                }
            }
            s
        }
    }
}
fn label(name: &str) -> String {
    let (kind, action) = name.split_once('.').unwrap_or((name, ""));
    let verb = match action {
        "update" | "set" => "Edit",
        "create" => "Create",
        "describe" => "Edit description of",
        "delete" => "Delete",
        "move" => "Move",
        "rename" => "Rename",
        "setArtwork" => "Change artwork for",
        "remove" => "Remove",
        "add" => "Add",
        "import" => "Import",
        "capture" => "Find",
        _ => action,
    };
    let noun = match kind {
        "container" => "folder or list",
        "membership" => "list entry",
        "fieldValue" => "field value",
        "defaults" => "preferences",
        _ => kind,
    };
    format!("{verb} {noun}")
}
fn targets(args: &Value) -> Vec<String> {
    let mut keys = vec![];
    for key in ["id", "albumId", "listId", "viewKey", "fieldId", "unitId"] {
        if let Some(id) = args[key].as_str() {
            keys.push(id.to_owned());
        }
    }
    if let (Some(a), Some(f)) = (args["albumId"].as_str(), args["fieldId"].as_str()) {
        keys.push(format!("{a}:{f}"));
    }
    if let (Some(a), Some(row)) = (args["id"].as_str(), args.as_object()) {
        keys.extend(
            row.keys()
                .filter(|k| k.as_str() != "id")
                .map(|k| format!("{a}:{k}")),
        );
    }
    if let Some(items) = args["keys"].as_object() {
        keys.extend(items.keys().cloned());
    }
    keys
}
impl Queue {
    pub fn read(copy: &CollectionSnapshot, saves: &[Save]) -> Self {
        let mut queue = Self {
            changed: copy.elsewhere.as_ref().clone(),
            ..Self::default()
        };
        let active = saves
            .iter()
            .filter(|s| s.stage != Stage::Confirmed)
            .map(|s| &s.batch)
            .collect::<HashSet<_>>();
        for save in saves.iter().filter(|s| active.contains(&s.batch)) {
            let data = serde_json::to_value(&save.mutation).unwrap_or_default();
            let args = &data["args"];
            let name = data["name"].as_str().unwrap_or("Change").to_owned();
            let stage = save.stage;
            let id = save.mutation.mutation_id.clone();
            let mut what = label(&name);
            let mut subject = None;
            for key in targets(args) {
                if stage != Stage::Confirmed {
                    let marker = queue
                        .markers
                        .entry(key.clone())
                        .or_insert_with(|| (stage, id.clone()));
                    if state(stage).0 < state(marker.0).0 {
                        *marker = (stage, id.clone());
                    }
                }
                if subject.is_none() {
                    for (kind, field) in
                        [("album", "title"), ("container", "name"), ("field", "name")]
                    {
                        if let Ok(Some(row)) = copy.record::<Value>(kind, &key)
                            && let Some(s) = row[field].as_str()
                        {
                            subject = Some(s.to_owned());
                            break;
                        }
                    }
                }
            }
            if let Some(s) = subject.or_else(|| {
                ["name", "title", "link"]
                    .into_iter()
                    .find_map(|k| args[k].as_str().map(str::to_owned))
            }) {
                what.push_str(" · ");
                what.push_str(&s);
            }
            let compare = (stage == Stage::Conflict)
                .then(|| copy.comparison(save).ok())
                .flatten();
            let mut names = HashMap::new();
            if let Some(keys) = args["keys"].as_object() {
                for key in keys.keys() {
                    let value = [("album", "title"), ("container", "name")]
                        .into_iter()
                        .find_map(|(kind, field)| {
                            copy.record::<Value>(kind, key).ok().flatten()?[field]
                                .as_str()
                                .map(str::to_owned)
                        });
                    names.insert(key.clone(), value.unwrap_or_else(|| "Item position".into()));
                }
            }
            let answer = serde_json::to_value(&save.outcome).unwrap_or_default();
            queue
                .groups
                .entry(save.batch.clone())
                .or_default()
                .push(Attempt {
                    id,
                    stage,
                    name,
                    what,
                    data,
                    answer,
                    compare,
                    names,
                    share: None,
                    prerequisite: None,
                    retryable: tonaris_sync::can_retry(&save.mutation),
                });
        }
        let labels = queue
            .items()
            .map(|r| (r.id.clone(), r.what.clone()))
            .collect::<HashMap<_, _>>();
        for rows in queue.groups.values_mut() {
            for item in rows.iter_mut() {
                if let Some(dep) = item.answer["dependsOn"].as_str() {
                    item.prerequisite = labels.get(dep).cloned();
                }
            }
            rows.sort_by_key(|row| state(row.stage).0);
        }
        queue
    }
    pub fn include(&mut self, root: &str, mut shared: Self) {
        for row in shared.groups.values_mut().flatten() {
            row.share = Some(root.into());
            row.what = format!("Shared · {}", row.what);
        }
        self.markers.extend(shared.markers);
        self.groups.extend(shared.groups);
        self.changed.extend(shared.changed);
    }
    pub fn changes(&mut self, old: &CollectionSnapshot, new: &CollectionSnapshot) {
        if old.seq == new.seq {
            self.changed.clear();
            return;
        }
        for id in &*new.elsewhere {
            if let (Ok(Some(before)), Ok(Some(after))) = (
                old.record::<Value>("album", id),
                new.record::<Value>("album", id),
            ) {
                for key in [
                    "title",
                    "artistCredit",
                    "originalYear",
                    "recordingYearStart",
                    "recordingYearEnd",
                    "description",
                    "releaseType",
                    "isLive",
                    "artworkUrl",
                ] {
                    if before[key] != after[key] {
                        self.changed.insert(format!("{id}:{key}"));
                    }
                }
            }
        }
    }
    fn announcement(&self, had_edits: bool) -> String {
        let mut totals = BTreeMap::new();
        for row in self.items() {
            let (group, label, _) = state(row.stage);
            if group != Group::Completed {
                *totals.entry(label).or_insert(0_u32) += 1;
            }
        }
        if totals.is_empty() {
            return if had_edits {
                "No pending changes".into()
            } else {
                String::new()
            };
        }
        let counts = totals
            .iter()
            .map(|(label, n)| format!("{label}, {n}"))
            .collect::<Vec<_>>()
            .join(". ");
        format!("{counts}. Open Activity for details.")
    }
    fn items(&self) -> impl Iterator<Item = &Attempt> {
        self.groups.values().flatten()
    }
}
impl Attempt {
    fn reason(&self) -> String {
        let a = &self.answer;
        match self.stage {
            Stage::Failed => a["problem"]["detail"]
                .as_str()
                .or_else(|| a["problem"]["title"].as_str())
                .or_else(|| a["detail"].as_str())
                .or_else(|| a["code"].as_str())
                .unwrap_or("Couldn’t save. Check the original input.")
                .into(),
            Stage::Conflict => "A saved value changed while you were editing.".into(),
            Stage::Skipped => format!(
                "{} was {}. Resolve it before retrying.",
                self.prerequisite.as_deref().unwrap_or("A required step"),
                a["because"]
                    .as_str()
                    .unwrap_or("incomplete")
                    .replace('_', " ")
            ),
            Stage::NeedsInput if self.name == "trash.recover" => {
                "Review the restore in Trash.".into()
            }
            Stage::NeedsInput => "Choose a match or enter details in Add albums.".into(),
            Stage::NeedsApproval => "Review the request in Pending approvals.".into(),
            Stage::Unconfirmed => {
                "Waiting for confirmation. Tonaris will check again when connected.".into()
            }
            Stage::Waiting => "Waiting for the collection to catch up.".into(),
            Stage::Pending => "Waiting to save.".into(),
            Stage::Confirmed => String::new(),
        }
    }
    fn fields(&self, mut body: Div) -> Div {
        let target = &self.data["args"];
        let current = match &self.compare {
            Some(Comparison::New(next)) => &next["base"],
            _ => &Value::Null,
        };
        let base = &self.data["base"];
        let mut keys = base
            .as_object()
            .map_or_default(|m| m.keys().cloned().collect::<Vec<_>>());
        let conflicts = self.answer["conflicts"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        for c in conflicts {
            if let Some(k) = c["field"].as_str()
                && !keys.iter().any(|a| a == k)
            {
                keys.push(k.to_owned());
            }
        }
        for key in keys {
            let original = conflicts.iter().find(|c| c["field"] == key);
            let attempted = if self.name == "order.set" {
                &target["keys"][&key]
            } else {
                target
                    .get(&key)
                    .or_else(|| original.map(|c| &c["attempted"]))
                    .unwrap_or(&Value::Null)
            };
            let saved = current.get(&key).unwrap_or_else(|| {
                if matches!(self.compare, Some(Comparison::Gone) | None) {
                    original.map_or(&Value::Null, |v| &v["current"])
                } else {
                    attempted
                }
            });
            let before = base
                .get(&key)
                .or_else(|| original.map(|v| &v["base"]))
                .unwrap_or(&Value::Null);
            let mut field = block().child(title(
                self.names
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| caption(&key)),
            ));
            for (label, value) in [
                ("Original", before),
                ("Current", saved),
                ("Yours", attempted),
            ] {
                field = field.child(
                    line()
                        .items_start()
                        .child(muted(label).w(px(76.)).flex_shrink_0())
                        .child(div().min_w_0().flex_1().child(text(value))),
                );
            }
            body = body.child(field);
        }
        body
    }
}
impl Activity {
    pub fn highlight(&self, id: &str) -> bool {
        self.recent.contains_key(id)
    }
    pub fn field(&self, id: &str, key: &str, d: Div) -> Div {
        if self.recent.is_empty() && self.queue.markers.is_empty() {
            return d;
        }
        let paired = match key {
            "releaseType" => Some("isLive"),
            "recordingYearStart" => Some("recordingYearEnd"),
            _ => None,
        };
        let keys = std::iter::once(key)
            .chain(paired)
            .map(|k| format!("{id}:{k}"))
            .collect::<Vec<_>>();
        let mut d = d.when(keys.iter().any(|k| self.highlight(k)), |v| {
            v.bg(rgb(style::BG_SELECTED)).rounded_sm()
        });
        if let Some(marker) = keys.iter().find_map(|k| self.marker(k, false)) {
            d = d.flex().items_center().gap(px(4.)).child(marker);
        }
        d
    }
    pub fn indicator(&self, connection: (String, u32)) -> (String, u32) {
        let Some(row) = self.queue.items().min_by_key(|s| state(s.stage).0) else {
            return connection;
        };
        let (rank, label, color) = state(row.stage);
        if connection.0 != "Live" {
            return connection;
        }
        if rank <= Group::Unconfirmed {
            (label.into(), color)
        } else {
            ("Saving…".into(), style::INFO)
        }
    }
    pub fn marker(&self, id: &str, grid: bool) -> Option<gpui_kit::Stateful<Div>> {
        let (stage, key) = self.queue.markers.get(id)?;
        if self.pending.contains_key(key) {
            return None;
        }
        let (rank, label, color) = state(*stage);
        let symbol = match rank {
            Group::Unconfirmed => "?",
            Group::Pending => "◷",
            Group::Skipped => "–",
            _ => "!",
        };
        Some(
            div()
                .id(format!("save-{id}"))
                .role(gpui_kit::Role::Label)
                .aria_label(label)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(17.))
                .rounded_full()
                .bg(rgb(style::BG_PANEL))
                .text_color(rgb(color))
                .when(grid, |d| d.absolute().right(px(8.)).top(px(8.)))
                .child(symbol),
        )
    }
}
impl Workspace {
    pub(super) fn observe_saves(&mut self, mut queue: Queue, cx: &Context<'_, Self>) {
        let a = &mut self.activity;
        let now = Instant::now();
        let mut wake = [false; 2];
        let waiting = |r: &&Attempt| state(r.stage).0 == Group::Pending;
        let old = a
            .queue
            .items()
            .filter(waiting)
            .map(|r| &r.id)
            .collect::<HashSet<_>>();
        let pending = queue
            .items()
            .filter(waiting)
            .map(|r| &r.id)
            .collect::<HashSet<_>>();
        a.pending.retain(|id, _| pending.contains(id));
        for id in pending.difference(&old) {
            a.pending.insert((*id).clone(), now);
            wake[0] = true;
        }
        a.visible.retain(|key, _| queue.groups.contains_key(key));
        for key in queue.changed.drain() {
            a.recent.insert(key, now);
            wake[1] = true;
        }
        a.announcement = queue.announcement(!a.queue.groups.is_empty());
        a.queue = queue;
        for (start, delay) in wake.into_iter().zip([300, 1200]) {
            if start {
                let timer = cx.background_executor().timer(Duration::from_millis(delay));
                cx.spawn(async move |view, cx| {
                    timer.await;
                    let _ = view.update(cx, |v, cx| {
                        let items = if delay == 300 {
                            &mut v.activity.pending
                        } else {
                            &mut v.activity.recent
                        };
                        items.retain(|_, time| *time > now);
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }
    fn resolve(&mut self, choice: Resolution, cx: &mut Context<'_, Self>) {
        if self.activity.decision.is_some() {
            return;
        }
        let (reply, mut status) = tokio::sync::mpsc::unbounded_channel();
        let id = match &choice {
            Resolution::Dismiss(id) | Resolution::Apply(id, _) => Some(id),
            Resolution::Retry(ids) => ids.first(),
        };
        let Some(row) = self.activity.queue.items().find(|r| Some(&r.id) == id) else {
            return;
        };
        if let Some(root) = &row.share {
            self.send(Action::ResolveShare(root.clone(), choice, reply));
        } else {
            self.send(Action::Resolve(choice, reply));
        }
        self.activity.notice = None;
        self.activity.decision = Some(cx.spawn(async move |view, cx| {
            let ok = status.recv().await == Some(true);
            let _ = view.update(cx, |v, cx| {
                v.activity.decision = None;
                v.activity.notice = (!ok).then_some(
                    "Nothing was sent. Check the latest saved values and any required steps.",
                );
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn review(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(row) = self.activity.queue.items().find(|r| r.id == id) {
            self.activity.review = Some((id.to_owned(), row.compare.clone()));
        }
        self.open(Dialog::Review, w, cx);
    }
    pub(super) fn conflict_body(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some((id, old)) = &self.activity.review else {
            return body;
        };
        let Some(row) = self.activity.queue.items().find(|r| r.id == *id) else {
            return body.child(muted("This attempt is no longer waiting."));
        };
        body = row.fields(body.child(title(&row.what)));
        let keep = id.clone();
        let mut buttons = line().child(
            action("keep", "Keep current")
                .h(px(32.))
                .on_click(cx.listener(move |v, _, w, cx| {
                    v.resolve(Resolution::Dismiss(keep.clone()), cx);
                    v.close(w, cx);
                }))
                .test_support(),
        );
        let key = id.clone();
        match &row.compare {
            Some(Comparison::New(expected)) if *old == row.compare => {
                let expected = expected.clone();
                buttons = buttons.child(
                    action("apply", "Apply mine")
                        .h(px(32.))
                        .on_click(cx.listener(move |v, _, w, cx| {
                            v.resolve(Resolution::Apply(key.clone(), expected.clone()), cx);
                            v.close(w, cx);
                        }))
                        .test_support(),
                );
            }
            Some(Comparison::New(_)) => {
                body = body.child(muted("This changed again. Check the latest values."));
                buttons = buttons.child(
                    action("review-again", "Review again")
                        .h(px(32.))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            if let Some(row) = v.activity.queue.items().find(|r| r.id == key) {
                                v.activity.review = Some((key.clone(), row.compare.clone()));
                            }
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            Some(Comparison::Unchanged) => {
                body = body.child(muted("The current value already matches yours."));
            }
            _ => body = body.child(muted("This target is no longer available.")),
        }
        body.child(buttons)
    }
    fn empty_activity(&self, body: Div, status: &str) -> Div {
        if status == "Live" && self.recovered.is_empty() {
            return body.child(
                line()
                    .gap(px(12.))
                    .py(px(8.))
                    .child(style::icon("CloudCheck", style::FG_SECONDARY).size(px(22.)))
                    .child(
                        super::controls::column()
                            .gap(px(3.))
                            .child(super::controls::title("Up to date"))
                            .child(muted("Changes that need your attention will appear here.")),
                    ),
            );
        }
        body.child(muted("No changes waiting."))
    }
    pub(super) fn activity_summary(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        if self.activity.queue.groups.is_empty() && self.recovered.is_empty() {
            return self.activity_page(body, cx);
        }
        let (connection, color) = self.status();
        body = body.children(self.export_status());
        if connection != "Live" {
            body = body.child(muted(connection).text_color(rgb(color)));
        }
        if self.library.offline {
            body = body.child(muted(crate::welcome::last_sync(&self.library.copy)));
        }
        if !self.recovered.is_empty() {
            body = body.child(title("Unsaved text").text_color(rgb(style::WARNING)));
        }
        let mut totals = BTreeMap::new();
        for row in self.activity.queue.items() {
            *totals.entry(state(row.stage)).or_insert(0_u32) += 1;
        }
        for ((_, label, color), count) in totals {
            body = body.child(
                line()
                    .child(div().rounded_full().size(px(7.)).bg(rgb(color)))
                    .child(title(label).flex_1())
                    .child(muted(count.to_string())),
            );
        }
        body.child(super::controls::press(
            "show-activity",
            "View full report",
            cx,
            |v, w, cx| v.go("activity", w, cx),
        ))
    }

    pub(super) fn activity_page(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let a = &self.activity;
        body = body.max_w(px(720.)).children(self.export_status());
        let (status, _) = self.status();
        if status != "Live" && status != "Demo" {
            body = body.child(muted(status.clone()));
        }
        if !self.recovered.is_empty() {
            body = body.child(
                super::controls::line()
                    .child(super::controls::title("Unsaved text"))
                    .child(super::controls::press(
                        "copy-input",
                        "Copy",
                        cx,
                        |v, _, cx| {
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                v.recovered.join("\n"),
                            ));
                        },
                    ))
                    .child(super::controls::press(
                        "clear-input",
                        "Dismiss",
                        cx,
                        |v, _, _| v.recovered.clear(),
                    )),
            );
            for line in &self.recovered {
                body = body.child(muted(line));
            }
        }
        if self.library.offline {
            body = body.child(
                line()
                    .child(muted(crate::welcome::last_sync(&self.library.copy)))
                    .child(
                        action("Reconnect", "Reconnect")
                            .on_click(cx.listener(|v, _, _, _| v.send(Action::Retry)))
                            .test_support(),
                    ),
            );
        }
        if self.library.demo.is_some() {
            body = body.child(muted("Demo changes last until you close this window."));
        }
        if let Some(message) = a.notice {
            body = body.child(muted(message));
        }
        if a.queue.groups.is_empty() {
            return self.empty_activity(body, &status);
        }
        for (batch, rows) in a.queue.groups.iter().rev() {
            if rows.len() > 1 {
                let mut groups = BTreeMap::new();
                for s in rows {
                    *groups.entry(state(s.stage).0).or_insert(0_u32) += 1;
                }
                let counts = groups
                    .into_iter()
                    .map(|(i, n)| format!("{n} {}", i.label()))
                    .collect::<Vec<_>>()
                    .join(" · ");
                let mut heading = line().mt(px(12.)).child(title(counts).flex_1());
                let ids = rows
                    .iter()
                    .filter(|r| r.retryable && matches!(r.stage, Stage::Failed | Stage::Skipped))
                    .map(|r| r.id.clone())
                    .collect::<Vec<_>>();
                if !ids.is_empty() {
                    heading = heading.child(
                        action(format!("retry-{batch}"), "Retry failed and skipped")
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.resolve(Resolution::Retry(ids.clone()), cx);
                            }))
                            .test_support(),
                    );
                }
                body = body.child(heading);
            }
            let n = a.visible.get(batch).copied().unwrap_or(50);
            for row in rows.iter().take(n) {
                body = body.child(self.attempt(row, cx));
            }
            if n < rows.len() {
                let key = batch.clone();
                body = body.child(
                    action(
                        format!("more-{batch}"),
                        format!("Show more · {} remaining", rows.len() - n),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.activity.visible.insert(key.clone(), n + 50);
                        cx.notify();
                    }))
                    .test_support(),
                );
            }
        }
        body
    }
    fn attempt(&self, row: &Attempt, cx: &Context<'_, Self>) -> Div {
        let (_, status, color) = state(row.stage);
        let id = row.id.clone();
        let status = if self.library.offline && row.stage == Stage::Pending {
            "Queued on this device"
        } else {
            status
        };
        let mut head = line()
            .child(div().rounded_full().size(px(7.)).bg(rgb(color)))
            .child(muted(status))
            .child(title(&row.what).flex_1().truncate());
        let target = id.clone();
        match row.stage {
            Stage::Failed | Stage::Skipped if !row.retryable => {
                head = head.child(muted("Review the current scope before trying again."));
            }
            Stage::Failed | Stage::Skipped => {
                head = head.child(
                    action(format!("retry-{id}"), "Retry")
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.resolve(Resolution::Retry(vec![target.clone()]), cx);
                        }))
                        .test_support(),
                );
            }
            Stage::Conflict => {
                return block()
                    .child(
                        head.child(
                            action(format!("review-{id}"), "Review")
                                .on_click(cx.listener(move |v, _, w, cx| v.review(&target, w, cx)))
                                .test_support(),
                        ),
                    )
                    .child(muted(row.reason()));
            }
            Stage::NeedsInput => {
                let share = row.share.clone();
                let list = row.data["args"]["listId"].as_str().map(str::to_owned);
                let unit = (row.name == "trash.recover")
                    .then(|| row.data["args"]["unitId"].as_str().map(str::to_owned))
                    .flatten();
                head = head.child(
                    action(format!("input-{id}"), "Decide")
                        .on_click(cx.listener(move |v, _, w, cx| {
                            if let Some(root) = &share {
                                if unit.is_none()
                                    && let Some(key) = &list
                                {
                                    v.show_results(&format!("shared/{root}/{key}"), w, cx);
                                }
                            } else if let Some(unit) = &unit {
                                v.go("trash", w, cx);
                                v.restore(unit, w, cx);
                            } else {
                                v.show_results("unsorted", w, cx);
                            }
                        }))
                        .test_support(),
                );
            }
            Stage::NeedsApproval => {
                head = head.child(
                    action(format!("approval-{id}"), "Review")
                        .on_click(cx.listener(|v, _, w, cx| v.go("approvals", w, cx)))
                        .test_support(),
                );
            }
            Stage::Confirmed => return block().child(head),
            _ => return block().child(head).child(muted(row.reason())),
        }
        self.attempt_details(head, row, cx)
    }
    fn attempt_details(&self, head: Div, row: &Attempt, cx: &Context<'_, Self>) -> Div {
        let id = row.id.clone();
        let open = self.activity.expanded.contains(&id);
        let toggle = id.clone();
        let mut body = block()
            .child(
                head.child(
                    action(format!("dismiss-{id}"), "Dismiss")
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.resolve(Resolution::Dismiss(id.clone()), cx);
                        }))
                        .test_support(),
                ),
            )
            .child(
                line().child(muted(row.reason()).flex_1()).child(
                    action(
                        format!("input-toggle-{toggle}"),
                        if open { "Hide input" } else { "Show input" },
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if !v.activity.expanded.remove(&toggle) {
                            v.activity.expanded.insert(toggle.clone());
                        }
                        cx.notify();
                    }))
                    .test_support(),
                ),
            );
        if open && let Some(input) = row.data["args"].as_object() {
            for (key, value) in input {
                body = body.child(
                    line()
                        .items_start()
                        .child(muted(caption(key)).w(px(128.)))
                        .child(div().flex_1().min_w_0().child(text(value))),
                );
            }
        }
        body
    }
}

#[cfg(test)]
pub(super) async fn live(
    session: &tonaris_sync::Session,
    api: &tonaris_sync::Client,
    paths: tonaris_sync::Paths,
    album: &str,
) -> anyhow::Result<()> {
    use super::page::edit;
    use anyhow::Context as _;
    use serde_json::json;
    use tonaris_sync::{Session, Store};
    let mut disk = Store::open(paths.clone(), None)?;
    let item = |title: &str, base: &str| {
        edit(
            "album.update",
            json!({"id":album,"title":title}),
            json!({"title":base}),
        )
        .context("update")
    };
    let stale = item("Desktop", "Before")?;
    let id = stale.mutation_id.clone();
    let independent = edit(
        "album.describe",
        json!({"id":album,"description":"Saved offline"}),
        json!({"description":"Later edit"}),
    )
    .context("notes")?;
    let failed=super::capture::command("container.create",json!({"kind":"list","name":"Desktop order","parentId":null,"id":super::capture::id().map_err(anyhow::Error::msg)?})).map_err(anyhow::Error::msg)?;
    let failure = failed.mutation_id.clone();
    disk.enqueue(&[stale, independent, failed])?;
    assert_eq!(
        disk.snapshot()
            .record::<Value>("album", album)?
            .context("offline")?["title"],
        "Desktop"
    );
    drop(disk);
    let reconnect = Session::start(api.clone(), Store::open(paths.clone(), None)?)?;
    let mut updates = reconnect.subscribe();
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        updates.wait_for(|copy| {
            copy.saves().is_ok_and(|s| {
                s.iter()
                    .any(|r| r.mutation.mutation_id == id && r.stage == Stage::Conflict)
                    && s.iter()
                        .any(|r| r.mutation.mutation_id == failure && r.stage == Stage::Failed)
                    && s.iter().all(|r| state(r.stage).0 != Group::Pending)
            })
        }),
    )
    .await??;
    reconnect.stop().await;
    let mut resumed = Store::open(paths, None)?;
    let snap = resumed.snapshot();
    let attempts = snap.saves()?;
    let conflict = attempts
        .iter()
        .find(|r| r.mutation.mutation_id == id)
        .context("conflict")?;
    let Comparison::New(next) = snap.comparison(conflict)? else {
        anyhow::bail!("missing attempt");
    };
    assert_eq!(next["base"]["title"], "Second");
    assert_eq!(
        snap.record::<Value>("album", album)?
            .context("independent")?["description"],
        "Saved offline"
    );
    assert!(resumed.resolve(Resolution::Dismiss(failure))?);
    assert!(resumed.resolve(Resolution::Apply(id, next))?);
    let again = Session::start(api.clone(), resumed)?;
    let mut stream = session.subscribe();
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        stream.wait_for(|s| {
            s.record::<Value>("album", album)
                .ok()
                .flatten()
                .is_some_and(|v| v["title"] == "Desktop")
        }),
    )
    .await??;
    again.stop().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::demo_window_at;
    use super::*;
    use anyhow::Context as _;
    use gpui_kit::{TestAppContext, test::TestWindowExt as _};
    use serde_json::json;
    use tonaris_sync::{Paths, Store};
    #[gpui_kit::test]
    fn native_activity(cx: &mut TestAppContext) {
        let run = exercise(cx, 1280., 800.);
        assert!(run.is_ok(), "{run:?}");
    }
    #[gpui_kit::test]
    fn native_activity_compact(cx: &mut TestAppContext) {
        let run = exercise(cx, 960., 680.);
        assert!(run.is_ok(), "{run:?}");
    }
    #[gpui_kit::test]
    fn native_activity_wide(cx: &mut TestAppContext) {
        let run = exercise(cx, 1728., 1080.);
        assert!(run.is_ok(), "{run:?}");
    }
    fn check_announcements(w: &Window) {
        for (id, name) in [
            ("Sync status", "Offline"),
            ("save-progress", "Failed, 1"),
            ("save-progress", "Conflict, 1"),
        ] {
            assert!(
                w.find_all(id)
                    .iter()
                    .any(|entry| entry.label().is_some_and(|s| s.contains(name))),
                "missing {name}"
            );
        }
    }
    fn exercise(cx: &mut TestAppContext, width: f32, height: f32) -> anyhow::Result<()> {
        let (shell, window, mut events) = demo_window_at(cx, true, width, height)?;
        let dir = tempfile::tempdir()?;
        let path = Paths::at(dir.path(), dir.path(), "https://activity.test", "demo")?;
        let mut store = Store::open(path.clone(), None)?;
        let trace: Value = serde_json::from_str(include_str!(
            "../../../../../packages/domain/fixtures/sync.json"
        ))?;
        store.bootstrap(trace["snapshots"][0].to_string().as_bytes())?;
        let first = trace["writes"][0]["mutation"].clone();
        let key = first["mutationId"].as_str().context("missing key")?;
        let mut second = first.clone();
        second["mutationId"] = json!("two");
        store.enqueue(&[
            serde_json::from_value(first.clone())?,
            serde_json::from_value(second)?,
        ])?;
        store.answered(&[serde_json::from_value(trace["writes"][0]["responses"][1]["body"].clone())?,
            serde_json::from_value(json!({"mutationId":"two","outcome":{"status":"failed","code":"denied","problem":{"status":403,"title":"Denied","code":"denied","type":"about:blank"}}}))?
        ])?;
        drop(store);
        let mut reopened = Store::open(path, None)?;
        let snapshot = reopened.snapshot();
        let report = snapshot.reports()?.remove(0);
        let batch = report.batch;
        let queue = Queue::read(&snapshot, &report.items);
        assert!(
            matches!(&queue.items().next().context("missing conflict")?.compare,Some(Comparison::New(next)) if next["base"]["title"]=="Morning")
        );
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |v, cx| {
                v.library.demo = None;
                v.library.inbox = None;
                v.observe_saves(queue, cx);
            });
            w.render_frame(cx);
            let route = shell.read(cx).nav.current.id.clone();
            w.click("Sync status", cx);
            w.render_frame(cx);
            assert!(shell.read(cx).dialog == Some(Dialog::Activity));
            assert_eq!(shell.read(cx).nav.current.id, route);
            w.click("show-activity", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(shell.read(cx).nav.current.id, "activity");
            assert_eq!(shell.read(cx).status().0, "Offline");
            check_announcements(w);
            w.click(format!("review-{key}"), cx);
            w.render_frame(cx);
            assert_eq!(w.find_all("apply").len(), 1);
        })?;
        reopened.apply(&serde_json::from_value::<Vec<_>>(
            trace["streams"][0]["changes"].clone(),
        )?)?;
        let copy = reopened.snapshot();
        let queue = Queue::read(&copy, &copy.saves()?);
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |v, cx| {
                v.library.offline = false;
                v.observe_saves(queue, cx);
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.find_all("apply").is_empty());
            w.click("review-again", cx);
            w.render_frame(cx);
            w.click("apply", cx);
        })?;
        let mut choices = vec![];
        while let Ok(event) = events.try_recv() {
            if let Action::Resolve(choice, send) = event {
                choices.push(choice);
                let _ = send.send(true);
            }
        }
        assert!(
            matches!(choices.first(),Some(Resolution::Apply(_,preview)) if preview["base"]["title"]=="Shore")
        );
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click(format!("review-{key}"), cx);
            w.render_frame(cx);
            w.click("keep", cx);
        })?;
        let Action::Resolve(Resolution::Dismiss(old), tx) = events.try_recv()? else {
            anyhow::bail!("expected keep current");
        };
        assert_eq!(old, key);
        let _ = tx.send(true);
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click(format!("retry-{batch}"), cx);
        })?;
        assert!(
            matches!(events.try_recv(),Ok(Action::Resolve(Resolution::Retry(ids),_)) if ids==["two"])
        );
        Ok(())
    }
}
