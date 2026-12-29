use super::super::organize::reason;
use super::*;
use tonaris_sync::core::{
    tree::Tree,
    wire::{ContainerKind, SharedEntriesItem as Entry},
};

pub(super) fn token(text: &str) -> Option<String> {
    let url = url::Url::parse(text).ok()?;
    let key = url.path().strip_prefix("/s/")?.trim_end_matches('/');
    (matches!(url.scheme(), "http" | "https")
        && !key.is_empty()
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')))
    .then(|| key.into())
}
impl Workspace {
    pub(super) fn shared_rows(&self, mut body: Div, rows: &Shared, cx: &Context<'_, Self>) -> Div {
        body = body
            .child(self.sharing.entry("Save a Tonaris guest link"))
            .child(press(
                "save-reference",
                "Add to Shared with me",
                cx,
                |v, w, cx| {
                    if let Some(key) = token(&v.sharing.value(cx)) {
                        v.access_change("share.saveLink", json!({"token":key}), w, cx);
                    } else {
                        v.sharing.notice = Some("Paste the full guest link.".into());
                    }
                },
            ));
        if rows.entries.is_empty() {
            return body.child(muted("No shared folders or lists."));
        }
        for entry in &rows.entries {
            body = body.child(Self::reference(entry, cx));
        }
        body
    }
    fn reference(e: &Entry, cx: &Context<'_, Self>) -> Div {
        let name = e.name.as_deref().unwrap_or("Unavailable");
        let via = match (e.via.invitation, e.via.link) {
            (true, true) => "Invitation and link",
            (true, false) => "Invitation",
            _ => "Link",
        };
        let status = e
            .role
            .as_ref()
            .filter(|_| e.available)
            .map_or("Unavailable", role);
        let row = block().child(initials(
            e.owner.display_name.as_deref().unwrap_or("Member"),
            e.owner.avatar_hue,
            format!("{name} · {status} · {via}"),
        ));
        let mut actions = line().flex_wrap();
        if e.available {
            let target = format!("shared/{0}/{0}", e.container_id);
            let key = e.container_id.clone();
            let label = name.to_owned();
            actions = actions
                .child(press(format!("open-{key}"), "Open", cx, move |v, w, cx| {
                    if v.catalog.items.contains_key(&target) {
                        v.go(&target, w, cx);
                    } else {
                        v.send(Action::ReloadInbox);
                        v.sharing.notice = Some("Checking this share again…".into());
                    }
                }))
                .child(press(
                    format!("copy-{key}"),
                    "Copy to my collection",
                    cx,
                    move |v, w, cx| {
                        v.sharing.name = input(label.clone(), w, cx);
                        v.sharing_dialog(Place::Copy(key.clone(), "root".into()), w, cx);
                    },
                ));
        }
        if e.via.invitation {
            let key = e.container_id.clone();
            actions=actions.child(press(format!("leave-{key}"),"Leave share",cx,move|v,_,_|{
                v.confirm_share("Leave this invitation? Access through other invitations or a saved guest link stays.","share.leave",json!({"containerId":key}));
            }));
        }
        let key = e.container_id.clone();
        actions = actions.child(press(
            format!("remove-reference-{key}"),
            "Remove reference",
            cx,
            move |v, _, _| {
                v.confirm_share(
                    "Remove from Shared with me and search? This does not revoke invitations.",
                    "share.removeReference",
                    json!({"containerId":key}),
                );
            },
        ));
        row.child(actions)
    }
    pub(super) fn copy_share(&self, mut body: Div, p: &CopyPreview, cx: &Context<'_, Self>) -> Div {
        let m = &self.sharing;
        let Some(Place::Copy(key, to)) = &m.place else {
            return body;
        };
        let parent = (to != "root").then_some(to.clone());
        let target = self
            .catalog
            .items
            .get(to)
            .map_or("Unavailable", |i| i.name.as_str());
        body = body
            .child(muted(format!("Destination · {target}")))
            .child(m.entry("Find a folder"));
        let query = m.value(cx).to_lowercase();
        let mut destinations = self
            .catalog
            .owned
            .iter()
            .filter(|c| c.kind == ContainerKind::Folder && c.name.to_lowercase().contains(&query))
            .map(|c| (&c.id, &c.name))
            .collect::<Vec<_>>();
        destinations.sort_by_key(|(_, name)| *name);
        let path = |id: &str| {
            self.catalog
                .path(id)
                .into_iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
                .join(" / ")
        };
        let mut folders = column().gap(px(2.));
        for destination in
            std::iter::once("root").chain(destinations.iter().take(6).map(|(id, _)| id.as_str()))
        {
            let dest = destination.to_owned();
            let root = key.clone();
            folders = folders.child(
                press(
                    format!("dest-{dest}"),
                    path(destination),
                    cx,
                    move |v, _, cx| {
                        v.sharing.place = Some(Place::Copy(root.clone(), dest.clone()));
                        v.sharing.data = None;
                        v.sharing.notice = None;
                        v.load_sharing(cx);
                    },
                )
                .justify_start()
                .truncate()
                .aria_selected(destination == to)
                .when(destination != to, |d| d.bg(rgb(style::BG_PANEL))),
            );
        }
        body=body.child(folders).child(muted("Name of your copy")).child(Input::new(&m.name).id("copy-name").accessibility_label("Name of your copy"))
            .child(muted(format!("Adds {} folders, {} lists, {} new albums and {} custom fields. Reuses {} albums. This copy won’t follow future changes.",p.folders,p.lists,p.albums,p.fields,p.reused)));
        for f in &p.skipped_fields {
            body = body.child(muted(format!(
                "Skipped · {f} uses a different field type in your collection."
            )));
        }
        for problem in &p.problems {
            body = body.child(muted(problem));
        }
        let name = m.name.read(cx).value().trim_matches(space).to_owned();
        if let Err(e) = Tree::new(&self.catalog.owned).check_name(parent.as_deref(), &name, None) {
            return body.child(muted(reason(&e)));
        }
        if !p.problems.is_empty() || m.loading.is_some() || !self.catalog.items.contains_key(to) {
            return body;
        }
        let key = key.clone();
        body.child(press("make-copy", "Copy", cx, move |v, w, cx| {
            if let Ok(copy) = id() {
                v.access_change(
                    "share.copy",
                    json!({"containerId":key,"name":name,"parentId":parent,"copyId":copy}),
                    w,
                    cx,
                );
            }
        }))
    }
}
