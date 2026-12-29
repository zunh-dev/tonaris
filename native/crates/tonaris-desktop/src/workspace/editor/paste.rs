//! Pasting outside a text field in Edit uses the open album as the target.
//! Validate the whole paste first and offer one Undo for the batch.
use super::{Editor, LinkError, Workspace, label, page, parse_link};
use gpui_kit::{Context, Window};
use serde_json::json;
use tonaris_sync::core::wire::{Mutation, Service};

struct Replacement {
    service: Service,
    url: String,
    undo: Mutation,
}

impl Editor {
    fn pasted_links(&self, text: &str) -> Result<Vec<Replacement>, String> {
        let mut seen = Vec::new();
        let mut changes = Vec::new();
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            let (service, url) = match parse_link(line) {
                Ok(parsed) => (parsed.service, parsed.url),
                Err(LinkError::Short(url)) => (Service::Spotify, url),
                Err(LinkError::Unsupported) => {
                    return Err(
                        "Paste an album, track or playlist link from a supported service.".into(),
                    );
                }
            };
            if seen.contains(&service) {
                return Err(format!("Paste one {} link at a time.", label(&service)));
            }
            seen.push(service.clone());
            let stream = self
                .streams
                .iter()
                .find(|s| s.service == service)
                .ok_or("Unknown service.")?;
            if stream.old.as_ref() == Some(&url) {
                continue;
            }
            if stream.pending() {
                return Err("Wait for the short link to sync.".into());
            }
            let mut args = json!({"albumId":self.id,"service":service});
            let action = stream.old.as_ref().map_or("link.remove", |old| {
                args["url"] = json!(old);
                "link.set"
            });
            let undo = page::edit(action, args, json!({"url":url}))
                .ok_or("Couldn’t prepare this edit.")?;
            changes.push(Replacement { service, url, undo });
        }
        Ok(changes)
    }
}
impl Workspace {
    pub(in crate::workspace) fn paste_album_links(
        &mut self,
        text: &str,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if self.dialog.is_some()
            || !self.field_access()
            || text.trim().is_empty()
            || text.trim_start().starts_with(['{', '['])
            || !self
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| e.panel() && !e.focused(w, cx))
        {
            return false;
        }
        if !self.finish_editor(w, cx) {
            return true;
        }
        let Some(e) = &self.inspector.editor else {
            return false;
        };
        match e.pasted_links(text) {
            Err(reason) => self.message = Some(reason),
            Ok(plan) if plan.is_empty() => {
                self.message = Some("This album already has those links.".into());
            }
            Ok(plan) => {
                let message = if let [change] = plan.as_slice() {
                    let verb = if e.value(change.service.as_str(), cx).is_empty() {
                        "Added"
                    } else {
                        "Replaced"
                    };
                    format!("{verb} the {} link", label(&change.service))
                } else {
                    format!("Saved {} links", plan.len())
                };
                for item in &plan {
                    e.set(item.service.as_str(), item.url.clone(), w, cx);
                }
                if self.commit_album(w, cx) {
                    self.message = None;
                    self.organize.undo = None;
                    self.organize.undo_entries =
                        Some((message, plan.into_iter().map(|item| item.undo).collect()));
                    self.expire_removal(cx);
                }
            }
        }
        cx.notify();
        true
    }
}
