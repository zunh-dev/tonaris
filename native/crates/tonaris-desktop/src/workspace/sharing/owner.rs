use super::*;
use tonaris_sync::core::wire::ShareSettingsInvitationsItem as Grant;

fn audience(g: &Grant) -> &str {
    g.display_name
        .as_deref()
        .or(g.email.as_deref())
        .unwrap_or("Member")
}
impl Workspace {
    pub(super) fn owner_controls(
        &self,
        mut body: Div,
        info: &ShareSettings,
        people: Option<&People>,
        cx: &Context<'_, Self>,
    ) -> Div {
        let Some(item) = self.catalog.items.get(&info.container_id) else {
            return body.child(muted("This item is unavailable."));
        };
        body = body.child(title(item.label()));
        if item.folder() {
            body = body.child(muted(
                "Access includes every folder and list inside, now and in the future.",
            ));
        }
        body=body.child(muted("Viewers see no custom fields. Editors see all fields and can add, change or delete items. Their changes stay in your collection. Only you manage fields, sharing and Trash."));
        if info.owner_display_name.is_none() {
            return body
                .child(self.sharing.entry("Add a display name to share"))
                .child(press("share-name", "Save name", cx, |v, w, cx| {
                    let name = v.sharing.value(cx);
                    if name.is_empty() {
                        v.sharing.notice = Some("Enter a display name.".into());
                        return;
                    }
                    v.access_change("account.setDisplayName", json!({"displayName":name}), w, cx);
                }));
        }
        let target = info.container_id.clone();
        let m = &self.sharing;
        let mut roles = line();
        for edit in [false, true] {
            let label = if edit { "Can edit" } else { "Can view" };
            let chosen = m.can_edit == edit;
            roles = roles.child(
                press(label, label, cx, move |v, _, _| v.sharing.can_edit = edit)
                    .aria_selected(chosen)
                    .when(!chosen, |d| d.bg(rgb(style::BG_RAISED))),
            );
        }
        body = body.child(m.entry("Invite by name or email")).child(
            roles.child(div().flex_1()).child(press(
                "share-invite",
                "Invite",
                cx,
                move |v, w, cx| v.invite(&target, None, w, cx),
            )),
        );
        let query = m.value(cx);
        if let Some(list) = people {
            for p in list
                .people
                .iter()
                .filter(|p| {
                    !info.invitations.iter().any(|g| g.person_id == p.id)
                        && matches_person(p.display_name.as_deref(), p.email.as_deref(), &query)
                })
                .take(if query.is_empty() { 8 } else { m.limit })
            {
                let who = p.id.clone();
                let key = info.container_id.clone();
                body = body.child(
                    line()
                        .child(initials(
                            p.display_name.as_deref().unwrap_or("Member"),
                            p.avatar_hue,
                            p.email
                                .clone()
                                .or_else(|| {
                                    p.shares_with_you
                                        .as_ref()
                                        .map(|s| format!("Shares {s} with you"))
                                })
                                .unwrap_or_default(),
                        ))
                        .child(press(
                            format!("invite-{who}"),
                            "Invite",
                            cx,
                            move |v, w, cx| v.invite(&key, Some(&who), w, cx),
                        )),
                );
            }
        }
        if !info.invitations.is_empty() {
            body = body.child(title("People with access"));
        }
        for g in &info.invitations {
            body = body.child(Self::grant(g, cx));
        }
        if !info.inherited.is_empty() {
            body = body.child(title("Access through folders"));
            for through in &info.inherited {
                body = body.child(muted(format!(
                    "{} · {} people{}",
                    through.name,
                    through.people,
                    if through.link { " · guest link" } else { "" }
                )));
            }
        }
        Self::guest_link(body, info, cx)
    }
    fn invite(&mut self, key: &str, who: Option<&str>, w: &Window, cx: &mut Context<'_, Self>) {
        let Ok(grant) = id() else { return };
        let mut args = json!({"containerId":key,"grantId":grant,"role":if self.sharing.can_edit{"edit"}else{"view"}});
        if let Some(person) = who {
            args["personId"] = json!(person);
        } else {
            let email = self.sharing.value(cx);
            if email.is_empty() {
                self.sharing.notice = Some("Enter an email or choose a person.".into());
                return;
            }
            args["email"] = json!(email);
        }
        self.access_change("share.invite", args, w, cx);
    }
    fn guest_link(mut body: Div, info: &ShareSettings, cx: &Context<'_, Self>) -> Div {
        body=body.child(title("Guest link")).child(muted("Anyone with the link can view and forward it. Turning it off leaves invitations and inherited access in place."));
        let target = info.container_id.clone();
        if let Some(link) = &info.link {
            let url = link.url.clone();
            body = body.child(muted(&url).truncate());
            body.child(line().child(press("copy-url","Copy link",cx,move|v,_,cx|{
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url.clone()));
                v.sharing.notice=Some("Link copied.".into());
            })).child(press("disable-guest","Turn off link",cx,move|v,_,_|{
                if let Ok(link)=id(){
                    v.confirm_share("Turn off this link permanently? A new link will have a different address. Invitations and inherited access stay.","share.setLink",json!({"containerId":target,"enabled":false,"linkId":link}));
                }
            })))
        } else {
            body.child(press(
                "enable-guest",
                "Turn on link",
                cx,
                move |v, w, cx| {
                    if let Ok(link) = id() {
                        v.access_change(
                            "share.setLink",
                            json!({"containerId":target,"enabled":true,"linkId":link}),
                            w,
                            cx,
                        );
                    }
                },
            ))
        }
    }
    fn grant(g: &Grant, cx: &Context<'_, Self>) -> Div {
        let key = g.id.clone();
        let editable = g.role.as_str() == "edit";
        let delivery = g.email_status.as_ref().map_or("", |s| s.as_str());
        let status = if g.status.as_str() == "accepted" {
            "Accepted".to_owned()
        } else {
            match delivery {
                "failed" => "Email failed",
                "unknown" => "Delivery uncertain",
                "sending" => "Sending email",
                "sent" => "Pending · Sent",
                _ => "Pending",
            }
            .to_owned()
        };
        let mut row = line().flex_wrap().child(initials(
            audience(g),
            g.avatar_hue,
            format!("{} · {status}", role(&g.role)),
        ));
        if let Some(folder) = &g.editable_through {
            row = row.child(muted(format!("Can edit through {}.", folder.name)));
        }
        let mut actions=line().child(press(format!("role-{key}"),if editable{"Change to view"}else{"Change to edit"},cx,move|v,w,cx|{
            let args=json!({"grantId":key,"role":if editable{"view"}else{"edit"}});
            if editable {v.access_change("share.setRole",args,w,cx);}
            else{v.confirm_share("Give edit access? They will see all your custom fields and can change or delete content inside this share. Their changes stay in your collection.","share.setRole",args);}
        }));
        if matches!(delivery, "failed" | "unknown") && g.status.as_str() == "pending" {
            let grant = g.id.clone();
            actions = actions.child(press(
                format!("resend-{grant}"),
                "Resend",
                cx,
                move |v, w, cx| {
                    v.access_change("share.resendInvitation", json!({"grantId":grant}), w, cx);
                },
            ));
        }
        let who = audience(g).to_owned();
        let grant = g.id.clone();
        row.child(actions.child(press(format!("revoke-{grant}"),"Remove access",cx,move|v,_,_|v.confirm_share(
            format!("Remove the direct invitation for {who}? Access through other folders or links and copies already made will stay."),"share.revoke",json!({"grantId":grant})))))
    }
}
