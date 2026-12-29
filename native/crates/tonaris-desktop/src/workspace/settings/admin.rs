use super::*;
use wire::{Admissions, Members, Operations};
const INVITES: &str = "/v1/admin/admissions/invitations";
impl Workspace {
    pub(super) fn admissions(
        &self,
        mut body: Div,
        data: &Admissions,
        cx: &Context<'_, Self>,
    ) -> Div {
        let paused = data.paused;
        body = body
            .child(
                line()
                    .child(
                        title(if paused {
                            "Admissions paused"
                        } else {
                            "Open by invitation"
                        })
                        .flex_1(),
                    )
                    .child(press(
                        "toggle-admissions",
                        if paused { "Resume" } else { "Pause" },
                        cx,
                        move |v, _, _| {
                            v.ask(
                                if paused {
                                    "Resume admissions? People with active invitations can join."
                                } else {
                                    "Pause admissions? Existing users can still sign in."
                                }
                                .into(),
                                Call::new(
                                    Method::PUT,
                                    "/v1/admin/admissions/paused",
                                    json!({"paused":!paused}),
                                    "Admissions updated.",
                                ),
                            );
                        },
                    )),
            )
            .child(entry(&self.settings.primary, "Email address to invite"))
            .child(
                line()
                    .child(press("issue", "Send invitation", cx, |v, w, cx| {
                        v.run_call(
                            Call::post(
                                INVITES,
                                json!({"email":v.settings.value(cx)}),
                                "Invitation issued.",
                            ),
                            w,
                            cx,
                        );
                    }))
                    .child(press("refresh-invites", "Refresh", cx, |v, w, cx| {
                        v.read_area(w, cx);
                    })),
            );
        for i in &data.invitations {
            let mut item = block().child(title(&i.email)).child(muted(format!(
                "{} · Email {} · Expires {}",
                i.status.as_str(),
                i.email_status.as_ref().map_or("unknown", |e| e.as_str()),
                date(&i.expires_at)
            )));
            if i.status.as_str() == "available" {
                let base = format!("{INVITES}/{}", i.id);
                let resend = Call::post(format!("{base}/resend"), json!({}), "Resend requested.");
                let revoke = Call::post(format!("{base}/revoke"), json!({}), "Invitation revoked.");
                let prompt = format!(
                    "Revoke the admission invitation for {}? The link will stop working.",
                    i.email
                );
                item = item.child(
                    line()
                        .child(press(
                            format!("resend-{}", i.id),
                            "Resend",
                            cx,
                            move |v, w, cx| v.run_call(resend.clone(), w, cx),
                        ))
                        .child(press(
                            format!("revoke-{}", i.id),
                            "Revoke",
                            cx,
                            move |v, _, _| v.ask(prompt.clone(), revoke.clone()),
                        )),
                );
            }
            body = body.child(item);
        }
        body
    }
    pub(super) fn members(&self, mut body: Div, data: &Members, cx: &Context<'_, Self>) -> Div {
        let m = &self.settings;
        if let Form::Recovery(id) = &m.form {
            let Some(member) = data.members.iter().find(|r| &r.id == id) else {
                return body.child(muted("Member unavailable."));
            };
            let path = format!("/v1/admin/members/{id}/recovery");
            return body.child(title(format!("Recover sign-in email for {}",member.email)))
                .child(muted("Verify ownership outside Tonaris first. After verification of the new address, all existing sign-ins and passkeys are removed."))
                .child(entry(&m.primary,"New email address")).child(entry(&m.secondary,"How did you verify ownership?"))
                .child(line().child(press("disconnect",if m.disconnect{"✓ Also revoke AI connections"}else{"Also revoke AI connections"},cx,|v,_,_|v.settings.disconnect = !v.settings.disconnect).aria_selected(m.disconnect)))
                .child(line().child(press("cancel-request","Cancel",cx,|v,_,_|v.settings.form=Form::Normal)).child(press("start-recovery","Send verification",cx,move|v,w,cx|{
                    let args=json!({"newEmail":v.settings.value(cx),"reason":v.settings.other(cx),"disconnectConnections":v.settings.disconnect});
                    v.run_call(Call::post(&path,args,"Waiting for verification."),w,cx);
                })));
        }
        body = body.child(entry(&m.query, "Find by name or email"));
        let query = m.query.read(cx).value().to_lowercase();
        for r in &data.members {
            let label = r
                .display_name
                .as_ref()
                .map_or_else(|| r.email.clone(), |name| format!("{name} · {}", r.email));
            if !label.to_lowercase().contains(query.trim()) {
                continue;
            }
            let key = r.id.clone();
            let mut row = block()
                .child(title(label))
                .child(muted(format!("Joined {}", date(&r.joined_at))));
            if let Some(pending) = &r.recovery {
                let prompt = format!("Cancel the recovery to {}?", pending.new_email);
                row = row.child(
                    line()
                        .child(
                            muted(format!("Waiting for verification · {}", pending.new_email))
                                .flex_1(),
                        )
                        .child(press(
                            format!("stop-{key}"),
                            "Cancel recovery",
                            cx,
                            move |v, _, _| {
                                v.ask(
                                    prompt.clone(),
                                    Call::remove(
                                        format!("/v1/admin/members/{key}/recovery"),
                                        "Recovery cancelled.",
                                    ),
                                );
                            },
                        )),
                );
            } else {
                row = row.child(line().child(press(
                    format!("recover-{key}"),
                    "Recover sign-in email…",
                    cx,
                    move |v, w, cx| {
                        v.settings.primary = input(String::new(), w, cx);
                        v.settings.secondary = input(String::new(), w, cx);
                        v.settings.form = Form::Recovery(key.clone());
                        v.settings.disconnect = false;
                        v.top();
                    },
                )));
            }
            body = body.child(row);
        }
        body
    }
    pub(super) fn operations(mut body: Div, ops: &Operations, cx: &Context<'_, Self>) -> Div {
        body = body.child(title("Recent failed jobs"));
        if ops.failed_jobs.is_empty() {
            body = body.child(muted("No failed jobs."));
        }
        for job in &ops.failed_jobs {
            body = body.child(
                block()
                    .child(title(format!("{} · {} attempts", job.kind, job.attempts)))
                    .child(muted(date(&job.dead_at)))
                    .child(muted(job.last_error.as_deref().unwrap_or("No details."))),
            );
        }
        body.child(line().child(press("test-error","Send a redacted test error…",cx,|v,_,_|{
            v.ask("Send a synthetic error to logs and monitoring? This intentionally returns HTTP 500.".into(),Call::post("/v1/admin/operations/test-error",json!({}),"The test returned HTTP 500. Check the redacted report in monitoring."));
        })))
    }
}
