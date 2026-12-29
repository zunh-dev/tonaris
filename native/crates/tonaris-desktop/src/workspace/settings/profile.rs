use super::*;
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
    if about.chars().count() > 160 {
        return Err("Use at most 160 characters for About.".into());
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
impl Workspace {
    fn save_profile(&mut self, edits: Vec<Edit>, w: &Window, cx: &Context<'_, Self>) {
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline && self.settings.sending.is_none())
        else {
            return;
        };
        let favorites = edits
            .first()
            .is_some_and(|(key, _)| *key == "account.setFavorites");
        let job = remote.runtime.spawn(async move {
            for (name, args) in edits {
                sharing::online(&remote.api, name, args).await?;
            }
            Profile::read(&remote.api)
                .await
                .map_err(|_| "Saved. Refresh to see the latest profile.".to_owned())
        });
        self.settings.sending = Some(cx.spawn_in(w, async move |view, cx| {
            let answer = job
                .await
                .unwrap_or_else(|_| Err("Couldn’t confirm the change. Check your profile.".into()));
            let _ = view.update_in(cx, |v, w, cx| {
                let m = &mut v.settings;
                m.sending = None;
                if m.area == Some(Area::Profile) {
                    match answer {
                        Ok(fresh) => {
                            m.profile_name = Some(
                                fresh
                                    .me
                                    .display_name
                                    .clone()
                                    .unwrap_or_else(|| fresh.me.email.clone()),
                            );
                            m.notice = Some("Profile saved.".into());
                            if favorites {
                                m.query = input(String::new(), w, cx);
                            }
                            m.data = Some(Content::Profile(fresh));
                        }
                        Err(e) => m.notice = Some(e),
                    }
                    v.top();
                }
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
                    move |v, _, _| v.settings.hue = hue,
                )
                .aria_label(label)
                .aria_selected(active)
                .rounded_full()
                .px(px(3.))
                .h(px(38.))
                .min_w(px(38.))
                .gap(px(5.))
                .bg(rgb(style::BG_PANEL))
                .when(active, |d| d.border_1().border_color(rgb(style::FOCUS)))
                .child(avatar(&name, hue)),
            );
        }
        body = body
            .child(palette)
            .child(entry(&m.secondary, "About"))
            .child(muted(format!(
                "{} / 160 · Visible only to your people.",
                about.chars().count()
            )));
        match changes(p, &name, &about, m.hue) {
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
        body = body.child(title("Favorite albums")).child(muted(
            "Choose up to four. Your people see their covers, titles and artists.",
        ));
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
        if ids.len() >= 4 {
            return body;
        }
        let q = &self.settings.query;
        body = body.child(entry(q, "Find by album or artist"));
        let query = q.read(cx).value();
        if query.trim().is_empty() {
            return body;
        }
        let Ok((_, hits)) = self.library.copy.search("album", &query, 12) else {
            return body;
        };
        for id in hits.into_iter().filter(|id| !ids.contains(id)) {
            if let Ok(Some(album)) = self.library.copy.record::<wire::Album>("album", &id) {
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
