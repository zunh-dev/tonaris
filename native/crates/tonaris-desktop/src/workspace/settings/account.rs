use super::*;
use wire::{Account, EmailChange, Passkey};
const EMAIL: &str = "/v1/account/email-change";
impl Workspace {
    pub(super) fn account_view(
        &self,
        mut body: Div,
        a: &Account,
        keys: &[Passkey],
        email: &EmailChange,
        cx: &Context<'_, Self>,
    ) -> Div {
        let m = &self.settings;
        if matches!(m.form, Form::Delete) {
            return self.deletion(body, a, cx);
        }
        if let Form::Rename(id) = &m.form {
            let path = format!("/v1/account/passkeys/{id}");
            return body.child(entry(&m.secondary, "Passkey name")).child(
                line()
                    .child(press("cancel-key", "Cancel", cx, |v, _, _| {
                        v.settings.form = Form::Normal;
                    }))
                    .child(press("save-key", "Save name", cx, move |v, w, cx| {
                        v.run_call(
                            Call::new(
                                Method::PATCH,
                                &path,
                                json!({"name":v.settings.other(cx)}),
                                "Passkey renamed.",
                            ),
                            w,
                            cx,
                        );
                    })),
            );
        }
        body = self.email_change(body, a, email, cx);
        body = body
            .child(line().child(press(
                "recovery-help",
                "Lost access to your email?",
                cx,
                |v, _, _| v.send(Action::RecoveryHelp),
            )))
            .child(title("Passkeys"));
        for k in keys {
            let id = k.id.clone();
            let key = id.clone();
            let label = k.name.clone();
            body = body.child(
                line()
                    .child(
                        column()
                            .flex_1()
                            .child(title(&k.name))
                            .child(muted(date(&k.created_at))),
                    )
                    .child(press(
                        format!("rename-{id}"),
                        "Rename",
                        cx,
                        move |v, w, cx| {
                            v.settings.secondary = input(label.clone(), w, cx);
                            v.settings.form = Form::Rename(id.clone());
                            v.top();
                        },
                    ))
                    .child(press(format!("remove-{key}"), "Remove", cx, {
                        let name = k.name.clone();
                        move |v, _, _| {
                            v.ask(
                                format!("Remove “{name}”? You can still sign in by email."),
                                Call::remove(
                                    format!("/v1/account/passkeys/{key}"),
                                    "Passkey removed.",
                                ),
                            );
                        }
                    })),
            );
        }
        body = body
            .child(
                line()
                    .child(press(
                        "add-passkey",
                        "Add passkey in browser",
                        cx,
                        |v, _, _| v.send(Action::NewKey),
                    ))
                    .child(press("sign-out", "Sign out", cx, |v, _, cx| {
                        v.send(if v.has_drafts(cx) {
                            Action::SignOutWithDraft
                        } else {
                            Action::SignOut
                        });
                    })),
            )
            .child(block().child(title("Danger zone")));
        self.danger(body, cx)
    }
    fn danger(&self, body: Div, cx: &Context<'_, Self>) -> Div {
        if self.library.creator {
            return body.child(muted(
                "The creator’s account runs admissions and can’t be deleted.",
            ));
        }
        body.child(muted(
            "Deleting your account permanently removes everything in it.",
        ))
        .child(
            line().child(
                press("delete-account", "Delete account…", cx, |v, w, cx| {
                    v.settings.secondary = input(String::new(), w, cx);
                    v.settings.form = Form::Delete;
                    v.top();
                })
                .text_color(rgb(style::DANGER)),
            ),
        )
    }
    fn deletion(&self, body: Div, a: &Account, cx: &Context<'_, Self>) -> Div {
        let mut body=body.child(title("Delete your account?"))
            .child(muted("Your whole collection, including Unsorted and Trash, your preferences and saved references will be removed permanently. Unsent changes and local drafts will be lost."))
            .child(muted("Shared content will become unavailable to everyone, including guests. All AI connections, passkeys and sign-ins will end. There’s no grace period or recovery from Trash."))
            .child(muted("Deleted data disappears from encrypted backups within 30 days. If a backup is restored, deletion is reapplied before the service reopens."))
            .child(title("Download your data first"))
            .child(muted("This ZIP is for your records. Tonaris can’t restore it."));
        body = self
            .export_controls(body, cx)
            .child(muted(format!("To confirm, type {}.", a.email)))
            .child(entry(&self.settings.secondary, "Confirm sign-in email"));
        let mut buttons = line().child(press("cancel-delete", "Cancel", cx, |v, _, _| {
            v.settings.form = Form::Normal;
        }));
        if !self.library.creator
            && self.settings.other(cx).eq_ignore_ascii_case(&a.email)
            && !self.settings.download.busy()
        {
            buttons = buttons.child(
                press(
                    "permanent-delete",
                    "Delete account permanently",
                    cx,
                    |v, _, cx| {
                        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                        v.send(Action::DeleteAccount(v.settings.other(cx), tx));
                        v.settings.sending = Some(cx.spawn(async move |view, cx| {
                            let message = rx
                                .recv()
                                .await
                                .unwrap_or_else(|| "Couldn’t confirm deletion.".into());
                            let _ = view.update(cx, |v, cx| {
                                v.settings.sending = None;
                                v.settings.notice = Some(message);
                                cx.notify();
                            });
                        }));
                    },
                )
                .text_color(rgb(style::DANGER)),
            );
        }
        body.child(buttons)
    }
}

impl Workspace {
    fn email_change(
        &self,
        mut body: Div,
        a: &Account,
        email: &EmailChange,
        cx: &Context<'_, Self>,
    ) -> Div {
        let m = &self.settings;
        body = body.child(title("Sign-in email")).child(muted(&a.email));
        if let Some(step) = &email.change {
            let address = if step.stage.as_str() == "current" {
                &a.email
            } else {
                &step.new_email
            };
            body = body
                .child(muted(format!(
                    "Changing to {}. Enter the code sent to {address}.",
                    step.new_email
                )))
                .child(entry(&m.primary, "Six-digit code"))
                .child(
                    line()
                        .flex_wrap()
                        .child(press("verify-email", "Verify code", cx, |v, w, cx| {
                            v.run_call(
                                Call::post(
                                    format!("{EMAIL}/verify"),
                                    json!({"code":v.settings.value(cx)}),
                                    "Code verified.",
                                ),
                                w,
                                cx,
                            );
                        }))
                        .child(press("resend-code", "Resend code", cx, |v, w, cx| {
                            v.run_call(
                                Call::post(format!("{EMAIL}/resend"), json!({}), "New code sent."),
                                w,
                                cx,
                            );
                        }))
                        .child(press("cancel-email", "Cancel change", cx, |v, w, cx| {
                            v.run_call(Call::remove(EMAIL.into(), "Change cancelled."), w, cx);
                        })),
                );
        } else {
            body=body.child(entry(&m.primary,"New email address")).child(muted("Verify your current address first, then the new one. Changing your email signs you out on other devices and keeps your passkeys."))
                .child(line().child(press("change-email","Change email",cx,|v,w,cx|v.run_call(Call::post(EMAIL,json!({"newEmail":v.settings.value(cx)}),"Check your current email for a code."),w,cx))));
        }
        body
    }
}
