use super::*;
use gpui_kit::TestSupportExt as _;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use wire::{Approval, ApprovalScope, Approvals, Connection, KnownSharing, Proposal, Sharing};

fn remaining(end: &str) -> i64 {
    OffsetDateTime::parse(end, &Rfc3339).map_or(0, |t| {
        (t - OffsetDateTime::now_utc()).whole_seconds().max(0)
    })
}
fn expiry(stamp: &str) -> String {
    let seconds = remaining(stamp);
    if seconds == 0 {
        "Expired".into()
    } else {
        format!("Expires in {}:{:02}", seconds / 60, seconds % 60)
    }
}
fn target(value: &str, web: &str) -> Option<Area> {
    let url = url::Url::parse(value).ok()?;
    if url.origin() != url::Url::parse(web).ok()?.origin()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let (page, id) = url
        .path()
        .strip_prefix('/')?
        .trim_end_matches('/')
        .split_once('/')?;
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        return None;
    }
    match page {
        "approvals" => Some(Area::Approval(id.into())),
        "proposals" => Some(Area::Proposal(id.into())),
        _ => None,
    }
}
pub(super) fn scope_lines(s: &ApprovalScope) -> Vec<String> {
    let mut lines = vec![];
    for a in &s.albums {
        let lists = a
            .lists
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "{} · {} · {}",
            a.title,
            a.artist,
            if lists.is_empty() { "Unsorted" } else { &lists }
        ));
    }
    for c in s.containers.iter().flatten() {
        lines.push(format!(
            "{} · {} · {} folders, {} lists inside",
            c.name,
            c.kind.as_str(),
            c.folders,
            c.lists
        ));
    }
    if let Some(n) = s.unsorted {
        lines.push(format!("{n} albums move to Unsorted."));
    }
    if let Some(f) = &s.field {
        lines.push(format!(
            "{} · {} · {} albums, {} in Trash",
            f.name,
            f.r#type.as_str(),
            f.albums,
            f.in_trash
        ));
        if let Some(n) = f.shared {
            lines.push(format!("{n} shared albums affected."));
        }
    }
    for option in s.options.iter().flatten() {
        lines.push(format!(
            "{} · {} albums, {} in Trash",
            option.label, option.albums, option.in_trash
        ));
    }
    if let Some(m) = &s.r#match {
        lines.push(format!(
            "{} · {} · {}",
            m.title,
            m.list_name.as_deref().unwrap_or("Unsorted"),
            m.link
        ));
    }
    if let Some(c) = &s.copy {
        let p = &c.preview;
        lines.push(format!(
            "Copy {} from {} to {} as “{}”.",
            c.name,
            c.owner_name.as_deref().unwrap_or("Member"),
            c.destination.as_deref().unwrap_or("Collection"),
            c.copy_name
        ));
        lines.push(format!(
            "{} folders, {} lists, {} new albums, {} reused, {} fields",
            p.folders, p.lists, p.albums, p.reused, p.fields
        ));
        for name in &p.skipped_fields {
            lines.push(format!("Skipped field · {name}"));
        }
        lines.extend(p.problems.iter().cloned());
    }
    for share in s.sharing.iter().flatten() {
        lines.push(match share {
            Sharing::Known(KnownSharing::Person(p)) => format!(
                "{} · {} through {}",
                p.name,
                if p.pending { "Invitation" } else { "Shared" },
                p.via.name
            ),
            Sharing::Known(KnownSharing::Link(l)) => format!("Guest link through {}", l.via.name),
            Sharing::Unknown(_) => "Unknown sharing effect. Update Tonaris to review.".to_owned(),
        });
    }
    // Checks bind the decision to the exact field usage. They are opaque to the user.
    if s.recoverable_days > 0 {
        lines.push(format!(
            "Recoverable from Trash for {} days.",
            s.recoverable_days
        ));
    } else if matches!(s.operation.as_str(), "delete_field" | "remove_options") {
        lines.push("Permanent. Trash cannot restore these values.".into());
    }
    lines
}
pub(super) fn complete(p: &Proposal, selected: &BTreeSet<u64>) -> bool {
    !selected.is_empty()
        && selected.iter().all(|n| {
            usize::try_from(*n)
                .ok()
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| p.items.get(i))
                .is_some_and(|item| item.after.iter().all(|parent| selected.contains(parent)))
        })
}
impl Workspace {
    pub(super) fn start_clock(&mut self, cx: &Context<'_, Self>) {
        let timer = cx.background_executor().clone();
        self.settings.clock = Some(cx.spawn(async move |view, cx| {
            loop {
                timer.timer(std::time::Duration::from_secs(1)).await;
                if view.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
    }
    pub(super) fn pending(&self, mut body: Div, q: &Approvals, cx: &Context<'_, Self>) -> Div {
        if q.approvals.is_empty() {
            body = body.child(muted("No requests waiting for approval."));
        }
        for item in &q.approvals {
            let id = item.id.clone();
            body = body.child(
                block().child(title(&item.summary)).child(
                    line()
                        .child(
                            muted(format!(
                                "{} · {}",
                                item.client_name.as_deref().unwrap_or("AI client"),
                                expiry(&item.expires_at)
                            ))
                            .flex_1(),
                        )
                        .child(press(
                            format!("review-{id}"),
                            "Review",
                            cx,
                            move |v, w, cx| v.select_area(Area::Approval(id.clone()), w, cx),
                        )),
                ),
            );
        }
        body.child(entry(
            &self.settings.query,
            "Private proposal or approval link",
        ))
        .child(
            line().child(press("open-review", "Open review", cx, |v, w, cx| {
                let text = v.settings.query.read(cx).value();
                if let Some(area) = v
                    .library
                    .artwork
                    .as_ref()
                    .and_then(|r| target(text.trim(), &r.endpoints.web))
                {
                    v.select_area(area, w, cx);
                } else {
                    v.settings.notice =
                        Some("Paste a review link from this Tonaris server.".into());
                    v.top();
                }
            })),
        )
    }
    pub(super) fn connections(
        &self,
        mut body: Div,
        clients: &[Connection],
        q: &Approvals,
        cx: &Context<'_, Self>,
    ) -> Div {
        body=self.pending(body,q,cx).child(title("Connected AI clients")).child(muted("To change a client’s mode, revoke it and connect it again. Your desktop sign-in is separate."));
        for c in clients {
            let name = c.client_name.as_ref().unwrap_or(&c.client_id).clone();
            let id = c.id.clone();
            let mode = match c.mode.as_ref().map(wire::ConnectionMode::as_str) {
                Some("manage") => "Manage collection",
                Some("read_only") => "Read-only",
                _ => "Unknown mode",
            };
            let last = c.last_used_at.as_deref().map_or_else(
                || "Not used yet".into(),
                |s| format!("Last used {}", date(s)),
            );
            body = body.child(
                block()
                    .child(line().child(title(&name).flex_1()).child(press(
                        format!("revoke-{id}"),
                        "Revoke",
                        cx,
                        move |v, _, _| {
                            v.ask(
                                format!("Revoke {name}? It will lose access to your collection."),
                                Call::remove(
                                    format!("/v1/connections/{id}"),
                                    "Connection revoked.",
                                ),
                            );
                        },
                    )))
                    .child(muted(format!(
                        "{mode} · Connected {} · {last}",
                        date(&c.connected_at)
                    ))),
            );
        }
        if clients.is_empty() {
            body = body.child(muted("No connected AI clients."));
        }
        let endpoint = self
            .library
            .artwork
            .as_ref()
            .map_or_default(|r| format!("{}/mcp", r.endpoints.origin));
        body = body.child(title("Connect an AI client")).child(
            line().child(muted(&endpoint).flex_1()).child(press(
                "copy-endpoint",
                "Copy",
                cx,
                move |_, _, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(endpoint.clone()));
                },
            )),
        );
        let mut picker = line();
        for (i, key) in ["Claude", "ChatGPT", "Codex"].into_iter().enumerate() {
            picker = picker.child(
                press(key, key, cx, move |v, _, _| v.settings.setup = i)
                    .aria_selected(i == self.settings.setup)
                    .when(i != self.settings.setup, |d| d.bg(rgb(style::BG_PANEL))),
            );
        }
        let steps = match self.settings.setup {
            0 => {
                "In Customize › Connectors, add a custom connector named Tonaris. Paste the server URL, continue and sign in. Choose a permission mode. Enable Tonaris under Connectors in a chat."
            }
            1 => {
                "In Plugins, add a custom MCP server. Enter Tonaris, the server URL and OAuth. Create and install the plugin. Sign in, choose a permission mode and mention @Tonaris in a chat."
            }
            _ => {
                "In Settings › MCP servers, add a Streamable HTTP server. Enter the URL, save and restart. Choose Authenticate, sign in and choose a permission mode."
            }
        };
        body.child(picker).child(muted(steps)).child(muted("Read-only allows searches and inspection. Manage collection also allows edits. Sensitive changes need your approval."))
    }
    pub(super) fn approval(mut body: Div, a: &Approval, cx: &Context<'_, Self>) -> Div {
        body = body
            .child(Self::return_queue(cx))
            .child(title(a.client_name.as_deref().unwrap_or("AI client")))
            .child(title(&a.summary));
        if a.state.as_str() != "pending" {
            return body.child(muted(match a.state.as_str() {
                "approved" => "Approved. Return to the client to continue.",
                "used" => "This approval was already used.",
                "declined" => "Declined.",
                _ => "This request is no longer available.",
            }));
        }
        body = body.child(muted(expiry(&a.expires_at)));
        for (index, effect) in scope_lines(&a.scope).into_iter().enumerate() {
            body = body.child(
                muted(&effect)
                    .id(format!("scope-{index}"))
                    .role(gpui_kit::Role::Label)
                    .aria_label(effect)
                    .test_support(),
            );
        }
        for effect in &a.consequences {
            body = body.child(title(effect));
        }
        if remaining(&a.expires_at) == 0 {
            return body;
        }
        let known = !matches!(a.scope.operation, wire::ApprovalScopeOperation::Unknown(_))
            && !a
                .scope
                .sharing
                .iter()
                .flatten()
                .any(|e| matches!(e, Sharing::Unknown(_)));
        let mut actions = line();
        for (decision, label) in [("decline", "Decline"), ("approve", "Approve")] {
            if !known && decision == "approve" {
                continue;
            }
            let end = a.expires_at.clone();
            let path = format!("/v1/approvals/{}/decision", a.id);
            actions = actions.child(
                press(label, label, cx, move |v, w, cx| {
                    if remaining(&end) > 0 {
                        v.run_call(
                            Call::post(&path, json!({"decision":decision}), "Decision recorded."),
                            w,
                            cx,
                        );
                    }
                })
                .when(
                    decision == "approve" && a.scope.operation.as_str() != "confirm_match",
                    |b| b.text_color(rgb(style::DANGER)),
                ),
            );
        }
        body.child(actions)
    }
    fn return_queue(cx: &Context<'_, Self>) -> Div {
        line().child(press("back-approvals", "All requests", cx, |v, w, cx| {
            v.select_area(Area::Queue, w, cx);
        }))
    }
    pub(super) fn proposal(&self, mut body: Div, p: &Proposal, cx: &Context<'_, Self>) -> Div {
        let selected = &self.settings.selected;
        let pending = p.state.as_str() == "pending" && remaining(&p.expires_at) > 0;
        body = body
            .child(Self::return_queue(cx))
            .child(title(p.client_name.as_deref().unwrap_or("AI client")))
            .child(muted(if p.state.as_str() == "pending" {
                expiry(&p.expires_at)
            } else {
                p.state.as_str().to_owned()
            }));
        body = body.child(muted(
            "People with access to shared albums and lists can see the changes you apply.",
        ));
        for (i, item) in p.items.iter().enumerate() {
            let Ok(n) = u64::try_from(i + 1) else {
                continue;
            };
            let mut row = block().child(title(format!("{n}. {}", item.target)));
            for text in &item.details {
                row = row.child(muted(text));
            }
            if !item.after.is_empty() {
                let required = item
                    .after
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                row = row.child(muted(format!("Requires changes {required}")));
            }
            if let Some(outcome) = &item.outcome {
                row = row.child(title(outcome));
            }
            if pending {
                let active = selected.contains(&n);
                row = row.child(
                    line().child(
                        press(
                            format!("select-{n}"),
                            if active { "✓ Selected" } else { "Select" },
                            cx,
                            move |v, _, _| {
                                if !v.settings.selected.remove(&n) {
                                    v.settings.selected.insert(n);
                                }
                            },
                        )
                        .aria_selected(active),
                    ),
                );
            }
            body = body.child(row);
        }
        if !pending {
            return body;
        }
        let valid = complete(p, selected);
        if !valid && !selected.is_empty() {
            body = body.child(muted("Select the required earlier changes too."));
        }
        let mut actions = line();
        for apply in [false, true] {
            if apply && !valid {
                continue;
            }
            let path = format!("/v1/proposals/{}/decision", p.id);
            let end = p.expires_at.clone();
            let (label, args) = if apply {
                (
                    format!("Apply selected ({})", selected.len()),
                    json!({"decision":"apply","selected":selected}),
                )
            } else {
                ("Discard".into(), json!({"decision":"discard"}))
            };
            actions = actions.child(press(label.clone(), label, cx, move |v, w, cx| {
                if remaining(&end) > 0 {
                    v.run_call(Call::post(&path, args.clone(), "Decision recorded."), w, cx);
                }
            }));
        }
        body.child(actions)
    }
}
