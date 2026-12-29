use super::*;
use gpui_cn::InputEvent;
use tonaris_sync::core::{
    normalize::space,
    tables::{MAX_ABOUT_LENGTH, MAX_FAVORITES, MAX_NAME_LENGTH},
};

fn normalized(value: &str) -> String {
    value
        .split(space)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
use wire::{Account, Audience, Favorites};

pub(super) struct Profile {
    pub me: Account,
    pub sharing: bool,
    pub(super) favorites: Favorites,
}
impl Profile {
    pub async fn read(api: &Client) -> anyhow::Result<Self> {
        let (me, scope, favorites) = tokio::try_join!(
            backend::read(api, "/v1/me"),
            backend::read::<Audience>(api, "/v1/sharing"),
            backend::read(api, "/v1/me/favorites")
        )?;
        Ok(Self {
            me,
            sharing: scope.shared.iter().any(|s| s.people || s.link),
            favorites,
        })
    }
}
type Edit = (&'static str, Value);
pub(super) fn changes(
    p: &Profile,
    name: &str,
    about: &str,
    hue: Option<u64>,
) -> Result<Vec<Edit>, String> {
    let mut edits = vec![];
    if name.is_empty() && p.sharing {
        return Err("Keep a display name while you have invitations or guest links.".into());
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!(
            "Use at most {MAX_NAME_LENGTH} characters for your name."
        ));
    }
    let about = normalized(about);
    if about.chars().count() > MAX_ABOUT_LENGTH {
        return Err(format!(
            "Use at most {MAX_ABOUT_LENGTH} characters for About."
        ));
    }
    if name != p.me.display_name.as_deref().unwrap_or_default() {
        edits.push((
            "account.setDisplayName",
            json!({"displayName":(!name.is_empty()).then_some(name)}),
        ));
    }
    if hue != p.me.avatar_hue {
        edits.push(("account.setAvatarColor", json!({"avatarHue":hue})));
    }
    if about != p.me.about.as_deref().unwrap_or_default() {
        edits.push((
            "account.setAbout",
            json!({"about":(!about.is_empty()).then_some(about)}),
        ));
    }
    Ok(edits)
}
#[derive(Default)]
pub(super) struct Pending {
    active: Option<Task<()>>,
    edits: Vec<Edit>,
}
impl Settings {
    fn profile_edits(&self, cx: &App) -> Result<Vec<Edit>, String> {
        if let Some(Content::Profile(p)) = &self.data {
            return changes(p, &self.value(cx), &self.other(cx), self.hue);
        }
        Ok(vec![])
    }
    pub(in crate::workspace) fn has_profile_draft(&self, cx: &App) -> bool {
        self.profile_saves.active.is_some() || !self.profile_edits(cx).is_ok_and(|v| v.is_empty())
    }
    pub(super) fn watch_profile(&self, w: &Window, cx: &mut Context<'_, Workspace>) {
        for field in [&self.primary, &self.secondary] {
            cx.subscribe_in(field, w, |v, input, event: &InputEvent, w, cx| {
                let m = &v.settings;
                if (*input == m.primary || *input == m.secondary)
                    && matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
                    && let Ok(edits) = m.profile_edits(cx)
                {
                    v.save_profile(edits, w, cx);
                }
            })
            .detach();
        }
    }
}
#[derive(Default)]
pub(super) struct Finder {
    query: String,
    snapshot: std::sync::Weak<tonaris_sync::CollectionSnapshot>,
    task: Option<Task<()>>,
    hits: Vec<String>,
}
impl Workspace {
    pub(super) fn find_favorites(&mut self, cx: &Context<'_, Self>) {
        use std::sync::Arc;
        let query = self.settings.query.read(cx).value().trim().to_owned();
        let copy = &self.library.copy;
        let f = &mut self.settings.finder;
        if query == f.query && f.snapshot.ptr_eq(&Arc::downgrade(copy)) {
            return;
        }
        f.query.clone_from(&query);
        f.snapshot = Arc::downgrade(copy);
        f.task = None;
        f.hits.clear();
        if query.is_empty() || self.library.offline {
            return;
        }
        let copy = copy.clone();
        let search = cx.background_spawn(async move { copy.search("album", &query, 50) });
        f.task = Some(cx.spawn(async move |view, cx| {
            let result = search.await;
            let _ = view.update(cx, |v, cx| {
                v.settings.finder.task = None;
                if let Ok((_, hits)) = result {
                    v.settings.finder.hits = hits;
                }
                cx.notify();
            });
        }));
    }
    fn save_profile(&mut self, edits: Vec<Edit>, w: &Window, cx: &Context<'_, Self>) {
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline)
        else {
            return;
        };
        let queue = &mut self.settings.profile_saves;
        for edit in edits {
            queue.edits.retain(|(key, _)| *key != edit.0);
            queue.edits.push(edit);
        }
        if queue.active.is_some() || queue.edits.is_empty() {
            return;
        }
        let edits = std::mem::take(&mut queue.edits);
        let sent = edits.clone();
        let job = remote.runtime.spawn(async move {
            for (name, args) in edits {
                sharing::online(&remote.api, name, args).await?;
            }
            Profile::read(&remote.api)
                .await
                .map_err(|_| "Saved. Refresh to see the latest profile.".to_owned())
        });
        queue.active = Some(cx.spawn_in(w, async move |view, cx| {
            let answer = job
                .await
                .unwrap_or_else(|_| Err("Couldn’t confirm the change. Check your profile.".into()));
            let _ = view.update_in(cx, |v, w, cx| {
                let m = &mut v.settings;
                m.profile_saves.active = None;
                if let Ok(fresh) = &answer {
                    m.set_name(&fresh.me);
                }
                if m.area == Some(Area::Profile) {
                    match answer {
                        Ok(fresh) => m.saved(fresh, &sent, w, cx),
                        Err(e) => {
                            m.notice = Some(e);
                            v.top();
                        }
                    }
                }
                v.save_profile(vec![], w, cx);
                cx.notify();
            });
        }));
    }
    fn save_favorites(&mut self, ids: &[String], w: &Window, cx: &Context<'_, Self>) {
        self.save_profile(
            vec![("account.setFavorites", json!({"albumIds":ids}))],
            w,
            cx,
        );
    }
    pub(super) fn profile_view(&self, mut body: Div, p: &Profile, cx: &Context<'_, Self>) -> Div {
        let m = &self.settings;
        let name = m.value(cx);
        let about = m.other(cx);
        body = body
            .child(entry(&m.primary, "Display name"))
            .child(muted(
                "People you share with see this name. Keep it filled while sharing.",
            ))
            .child(title("Avatar color"));
        let mut palette = line().flex_wrap().gap(px(5.));
        for (i, label) in [
            "Automatic",
            "Rose",
            "Red",
            "Orange",
            "Ochre",
            "Olive",
            "Green",
            "Teal",
            "Cyan",
            "Sky",
            "Blue",
            "Violet",
            "Magenta",
        ]
        .into_iter()
        .enumerate()
        {
            let hue = i.checked_sub(1).and_then(|i| u64::try_from(i * 30).ok());
            let active = m.hue == hue;
            palette = palette.child(
                press(
                    format!("hue-{i}"),
                    if i == 0 { "Auto" } else { "" },
                    cx,
                    move |v, w, cx| {
                        v.settings.hue = hue;
                        v.save_profile(
                            vec![("account.setAvatarColor", json!({"avatarHue":hue}))],
                            w,
                            cx,
                        );
                    },
                )
                .aria_label(label)
                .aria_selected(active)
                .rounded_full()
                .px(px(3.))
                .h(px(44.))
                .min_w(px(44.))
                .gap(px(5.))
                .bg(rgb(style::BG_PANEL))
                .when(active, |d| d.border_1().border_color(rgb(style::FOCUS)))
                .child(avatar(&name, hue)),
            );
        }
        body = body
            .child(palette)
            .child(muted("Automatic picks a color from your name."))
            .child(entry(&m.secondary, "About"))
            .child(muted(format!(
                "{} / {MAX_ABOUT_LENGTH} · Visible only to your people.",
                normalized(&about).chars().count()
            )));
        match changes(p, &name, &about, m.hue) {
            _ if m.profile_saves.active.is_some() => body = body.child(muted("Saving…")),
            Ok(edits) if !edits.is_empty() => {
                body = body.child(line().child(press(
                    "save-profile",
                    "Save profile",
                    cx,
                    move |v, w, cx| v.save_profile(edits.clone(), w, cx),
                )));
            }
            Err(e) => body = body.child(muted(e)),
            _ => (),
        }
        self.favorites(body, p, cx)
    }
    fn favorites(&self, mut body: Div, p: &Profile, cx: &Context<'_, Self>) -> Div {
        let list = &p.favorites.favorites;
        let ids = list.iter().map(|a| a.album_id.clone()).collect::<Vec<_>>();
        body = body.child(title("Favorite albums")).child(muted(format!(
            "Choose up to {MAX_FAVORITES}. Your people see their covers, titles and artists."
        )));
        for (i, a) in list.iter().enumerate() {
            let mut row = line();
            if let Ok(Some(album)) = self
                .library
                .copy
                .record::<wire::Album>("album", &a.album_id)
            {
                row = row.child(self.covers.sleeve(&album, 40.));
            }
            row = row.child(
                column()
                    .flex_1()
                    .child(title(&a.title))
                    .child(muted(if a.trashed {
                        "In Trash · Hidden until restored"
                    } else {
                        &a.artist_credit
                    })),
            );
            for (label, to) in [
                ("Up", i.checked_sub(1)),
                ("Down", (i + 1 < ids.len()).then_some(i + 1)),
                ("Remove", None),
            ] {
                let mut next = ids.clone();
                if let Some(j) = to {
                    next.swap(i, j);
                } else if label == "Remove" {
                    next.remove(i);
                } else {
                    continue;
                }
                row = row.child(press(
                    format!("favorite-{i}-{label}"),
                    label,
                    cx,
                    move |v, w, cx| v.save_favorites(&next, w, cx),
                ));
            }
            body = body.child(row);
        }
        if ids.len() >= MAX_FAVORITES {
            return body;
        }
        let q = &self.settings.query;
        body = body.child(entry(q, "Find by album or artist"));
        let query = q.read(cx).value();
        if query.trim().is_empty() {
            return body;
        }
        let finder = &self.settings.finder;
        if finder.task.is_some() {
            return body.child(muted("Searching…"));
        }
        if finder.hits.iter().all(|id| ids.contains(id)) {
            return body.child(muted("No other albums found."));
        }
        for id in finder.hits.iter().filter(|id| !ids.contains(id)) {
            if let Ok(Some(album)) = self.library.copy.record::<wire::Album>("album", id) {
                let mut next = ids.clone();
                next.push(id.clone());
                body = body.child(
                    line()
                        .child(self.covers.sleeve(&album, 36.))
                        .child(muted(format!("{} · {}", album.title, album.artist_credit)).flex_1())
                        .child(press(
                            format!("favorite-{id}"),
                            "Add",
                            cx,
                            move |v, w, cx| v.save_favorites(&next, w, cx),
                        )),
                );
            }
        }
        body
    }
}

impl Settings {
    fn saved(
        &mut self,
        fresh: Profile,
        sent: &[Edit],
        w: &mut Window,
        cx: &mut Context<'_, Workspace>,
    ) {
        let Some(Content::Profile(old)) = &self.data else {
            return;
        };
        let sent_value = |key| sent.iter().find(|e| e.0 == key).map(|e| &e.1);
        let name = self.value(cx);
        let about = normalized(&self.other(cx));
        // Preserve typing since submission, but pick up unrelated edits made on another device.
        if name == old.me.display_name.as_deref().unwrap_or_default()
            || sent_value("account.setDisplayName")
                .is_some_and(|s| s["displayName"].as_str().unwrap_or_default() == name)
        {
            let value = fresh.me.display_name.clone().unwrap_or_default();
            if value != name {
                self.primary.update(cx, |f, cx| f.set_value(value, w, cx));
            }
        }
        if about == old.me.about.as_deref().unwrap_or_default()
            || sent_value("account.setAbout")
                .is_some_and(|s| s["about"].as_str().unwrap_or_default() == about)
        {
            let value = fresh.me.about.clone().unwrap_or_default();
            if value != self.other(cx) {
                self.secondary.update(cx, |f, cx| f.set_value(value, w, cx));
            }
        }
        if !self
            .profile_saves
            .edits
            .iter()
            .any(|e| e.0 == "account.setAvatarColor")
        {
            self.hue = fresh.me.avatar_hue;
        }
        if sent_value("account.setFavorites").is_some() {
            self.query = input(String::new(), w, cx);
        }
        self.notice = Some("Profile saved.".into());
        self.data = Some(Content::Profile(fresh));
    }
}
