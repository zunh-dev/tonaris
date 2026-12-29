use super::*;
impl Workspace {
    pub(super) fn invitations(mut body: Div, rows: &Invitations, cx: &Context<'_, Self>) -> Div {
        if rows.invitations.is_empty() {
            return body.child(muted("No pending invitations."));
        }
        for entry in &rows.invitations {
            let yes = entry.id.clone();
            let no = yes.clone();
            body = body.child(
                block()
                    .child(initials(
                        entry.owner.display_name.as_deref().unwrap_or("Member"),
                        entry.owner.avatar_hue,
                        format!(
                            "{} · {} · {}",
                            entry.container.name,
                            entry.container.kind.as_str(),
                            role(&entry.role)
                        ),
                    ))
                    .child(
                        line()
                            .child(press(
                                format!("accept-{yes}"),
                                "Accept",
                                cx,
                                move |v, w, cx| {
                                    v.access_change("share.accept", json!({"grantId":yes}), w, cx);
                                },
                            ))
                            .child(press(
                                format!("decline-{no}"),
                                "Decline",
                                cx,
                                move |v, w, cx| {
                                    v.access_change("share.decline", json!({"grantId":no}), w, cx);
                                },
                            )),
                    ),
            );
        }
        body
    }
    pub(super) fn profile(mut body: Div, p: &Person, cx: &Context<'_, Self>) -> Div {
        let name = p
            .person
            .display_name
            .as_deref()
            .or(p.person.email.as_deref())
            .unwrap_or("Member");
        body = body.child(initials(
            name,
            p.person.avatar_hue,
            p.about.as_deref().unwrap_or_default(),
        ));
        if !p.favorites.is_empty() {
            body = body.child(title("Favorite albums"));
            for a in &p.favorites {
                body = body.child(muted(format!("{} · {}", a.title, a.artist_credit)));
            }
        }
        body = body.child(title("Shared with you"));
        if p.theirs.is_empty() {
            body = body.child(muted("Nothing shared with you."));
        }
        for item in &p.theirs {
            let path = format!("shared/{0}/{0}", item.container_id);
            body = body.child(
                line()
                    .child(
                        muted(format!(
                            "{} · {} · {}",
                            item.name,
                            role(&item.role),
                            item.status.as_str()
                        ))
                        .flex_1(),
                    )
                    .child(press(
                        format!("open-{}", item.grant_id),
                        "Open",
                        cx,
                        move |v, w, cx| {
                            if v.catalog.items.contains_key(&path) {
                                v.go(&path, w, cx);
                            } else {
                                v.go("shared", w, cx);
                            }
                        },
                    )),
            );
        }
        Self::outgoing(body, p, name, cx)
    }
    fn outgoing(mut body: Div, p: &Person, name: &str, cx: &Context<'_, Self>) -> Div {
        body = body.child(title("Shared by you"));
        if p.yours.is_empty() {
            body = body.child(muted("No active folders or lists shared by you."));
        }
        for item in &p.yours {
            let key = item.container_id.clone();
            body = body.child(
                line()
                    .child(
                        muted(format!(
                            "{} · {} · {}",
                            item.name,
                            role(&item.role),
                            item.status.as_str()
                        ))
                        .flex_1(),
                    )
                    .child(press(
                        format!("settings-{key}"),
                        "Share",
                        cx,
                        move |v, w, cx| v.sharing_dialog(Place::Owner(key.clone()), w, cx),
                    )),
            );
        }
        {
            let items = p
                .yours
                .iter()
                .map(|g| g.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let scope = if items.is_empty() {
                "any folders and lists in Trash".to_owned()
            } else {
                format!("{items} and any in Trash")
            };
            let prompt = format!(
                "Stop sharing with {name}? They lose your invitations to {scope}. Their shares with you, links and existing copies stay."
            );
            let who = p.person.id.clone();
            body = body.child(press(
                "revoke-person",
                "Stop sharing",
                cx,
                move |v, _, _| {
                    v.confirm_share(&prompt, "share.revokePerson", json!({"personId":who}));
                },
            ));
        }
        let who = p.person.id.clone();
        let prompt = format!(
            "Remove {name} from People and suggestions? Existing access stays. A later invitation can reconnect you."
        );
        body.child(press(
            "forget-person",
            "Remove from People",
            cx,
            move |v, _, _| v.confirm_share(&prompt, "people.remove", json!({"personId":who})),
        ))
    }
    pub(super) fn people(&self, mut body: Div, people: &People, cx: &Context<'_, Self>) -> Div {
        let m = &self.sharing;
        let query = m.value(cx);
        body = body.child(m.entry("Find a person"));
        let mut results = people
            .people
            .iter()
            .filter(|p| matches_person(p.display_name.as_deref(), p.email.as_deref(), &query))
            .peekable();
        if results.peek().is_none() {
            return body.child(muted(if query.is_empty() {
                "People you share with will appear here."
            } else {
                "No matching people."
            }));
        }
        for p in results.by_ref().take(m.limit) {
            let who = p.id.clone();
            let name = p
                .display_name
                .as_deref()
                .or(p.email.as_deref())
                .unwrap_or("Member");
            let info = format!(
                "Shared by you {} · With you {}",
                p.yours.lists + p.yours.folders,
                p.theirs.lists + p.theirs.folders
            );
            body = body.child(
                block().child(
                    line()
                        .child(initials(name, p.avatar_hue, info))
                        .child(press(
                            format!("person-{who}"),
                            "Profile",
                            cx,
                            move |v, w, cx| v.sharing_dialog(Place::Profile(who.clone()), w, cx),
                        )),
                ),
            );
        }
        if results.next().is_some() {
            body = body.child(press("more-people", "Show more", cx, |v, _, _| {
                v.sharing.limit += 60;
            }));
        }
        body
    }
}
