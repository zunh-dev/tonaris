//! Sharing writes are explicit, online-only requests. Presentation settings
//! stay personal even while the open collection belongs to someone else.
mod owner;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub use tests::live;
mod people;
mod shared;

use super::{
    Dialog, Workspace,
    capture::{command, id},
    controls::{avatar, block, column, line, muted, press, title},
    editor::input,
};
use crate::{backend, startup::Action, style};
use gpui_cn::InputState;
use gpui_kit::{App, Div, Entity, Task, Window, div, prelude::*, px, rgb};
use serde_json::{Value, json};
use tonaris_sync::core::{
    normalize::space,
    wire::{
        CommandShareInviteArgsRole as Role, CopyPreview, Invitations, KnownOutcome, Outcome,
        People, Person, ShareSettings, Shared,
    },
};

#[derive(Clone, PartialEq, Eq)]
enum Place {
    Owner(String),
    Profile(String),
    People,
    Invitations,
    Shared,
    Copy(String, String),
}
enum Data {
    Owner(ShareSettings, Option<People>),
    Profile(Person),
    People(People),
    Invitations(Invitations),
    Shared(Shared),
    Preview(CopyPreview),
}
impl Place {
    async fn read(&self, api: &tonaris_sync::Client) -> anyhow::Result<Data> {
        use backend::read;
        Ok(match self {
            Self::Owner(key) => {
                let path = format!("/v1/containers/{key}/sharing");
                let (settings, people) = tokio::join!(read(api, &path), read(api, "/v1/people"));
                Data::Owner(settings?, people.ok())
            }
            Self::Profile(key) => Data::Profile(read(api, &format!("/v1/people/{key}")).await?),
            Self::People => Data::People(read(api, "/v1/people").await?),
            Self::Invitations => Data::Invitations(read(api, "/v1/invitations").await?),
            Self::Shared => Data::Shared(read(api, "/v1/shared").await?),
            Self::Copy(key, to) => {
                Data::Preview(read(api, &format!("/v1/shared/{key}/copy?to={to}")).await?)
            }
        })
    }
}
struct Confirm {
    prompt: String,
    name: &'static str,
    args: Value,
}
pub(super) struct Sharing {
    place: Option<Place>,
    data: Option<Data>,
    query: Entity<InputState>,
    name: Entity<InputState>,
    can_edit: bool,
    confirm: Option<Confirm>,
    notice: Option<String>,
    loading: Option<Task<()>>,
    sending: Option<Task<()>>,
    limit: usize,
}
impl Sharing {
    pub fn new(w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        Self {
            place: None,
            data: None,
            query: input(String::new(), w, cx),
            name: input(String::new(), w, cx),
            can_edit: false,
            confirm: None,
            notice: None,
            loading: None,
            sending: None,
            limit: 60,
        }
    }
    fn value(&self, cx: &App) -> String {
        self.query.read(cx).value().trim_matches(space).to_owned()
    }
    fn entry(&self, label: &'static str) -> Div {
        column().child(muted(label)).child(
            style::input(&self.query)
                .id("share-entry")
                .accessibility_label(label),
        )
    }
    pub const fn title(&self) -> &'static str {
        match self.place {
            Some(Place::Copy(..)) => "Copy to my collection",
            Some(Place::Profile(_)) => "Profile",
            _ => "Share",
        }
    }
    fn clear(&mut self) {
        self.place = None;
        self.data = None;
        self.notice = None;
        self.confirm = None;
        self.loading = None;
        self.can_edit = false;
        self.limit = 60;
    }
}
fn role(r: &Role) -> &'static str {
    if r.as_str() == "edit" {
        "Can edit"
    } else {
        "Can view"
    }
}
fn matches_person(name: Option<&str>, address: Option<&str>, text: &str) -> bool {
    text.split_whitespace().all(|word| {
        [name, address]
            .into_iter()
            .flatten()
            .any(|value| tonaris_sync::core::normalize::matches(word, value))
    })
}
fn initials(name: &str, hue: Option<u64>, line2: impl Into<String>) -> Div {
    line().flex_1().child(avatar(name, hue)).child(
        column()
            .flex_1()
            .gap(px(2.))
            .child(title(name).truncate())
            .child(muted(line2).truncate()),
    )
}
pub(super) async fn online(
    api: &tonaris_sync::Client,
    name: &str,
    args: Value,
) -> Result<Value, String> {
    let message = command(name, args)?;
    match api.send_now(message).await {
        Ok(Outcome::Known(KnownOutcome::Confirmed(saved))) => Ok(saved.result),
        Ok(Outcome::Known(KnownOutcome::Failed(f))) => {
            Err(f.problem.detail.unwrap_or(f.problem.title))
        }
        _ => Err("Couldn’t confirm the change. Refresh before trying again.".into()),
    }
}
impl Workspace {
    pub(super) fn access_banner(&self, cx: &Context<'_, Self>) -> Option<Div> {
        let note = self.share_notice?;
        Some(
            line()
                .px(px(16.))
                .child(muted(note).flex_1())
                .when(!self.recovered.is_empty(), |d| {
                    d.child(press("review-unsaved", "Activity", cx, |v, w, cx| {
                        v.go("activity", w, cx);
                    }))
                })
                .child(press("dismiss-access", "Dismiss", cx, |v, _, _| {
                    v.share_notice = None;
                })),
        )
    }
    pub(super) fn reset_query(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.sharing.query = input(String::new(), w, cx);
    }
    pub(super) fn refresh_access(&mut self, cx: &Context<'_, Self>) {
        self.inbox_settings();
        let Some(place) = &self.sharing.place else {
            return;
        };
        if self.library.offline {
            self.sharing.clear();
            self.dialog = self.dialog.filter(|d| *d != Dialog::Sharing);
            return;
        }
        if matches!(
            place,
            Place::Copy(..) | Place::Shared | Place::Invitations | Place::Profile(_)
        ) {
            self.sharing.data = None;
            self.sharing.confirm = None;
            self.sharing.loading = None;
        }
        self.load_sharing(cx);
    }
    pub(super) fn check_sharing(&mut self, cx: &Context<'_, Self>) {
        if self.library.offline {
            self.sharing.clear();
            return;
        }
        if self.dialog == Some(Dialog::Sharing) {
            return;
        }
        let place = match self.nav.current.id.as_str() {
            "people" => Some(Place::People),
            "invitations" => Some(Place::Invitations),
            "shared" => Some(Place::Shared),
            _ => None,
        };
        if place == self.sharing.place {
            return;
        }
        self.sharing.clear();
        if let Some(place) = place {
            self.sharing.place = Some(place);
            self.load_sharing(cx);
        }
    }
    fn load_sharing(&mut self, cx: &Context<'_, Self>) {
        let Some(place) = self.sharing.place.clone() else {
            return;
        };
        let Some(remote) = self.library.artwork.clone() else {
            return;
        };
        if self.library.offline {
            return;
        }
        let job = remote
            .runtime
            .spawn(async move { place.read(&remote.api).await });
        self.sharing.loading=Some(cx.spawn(async move|view,cx|{
            let result=job.await;
            let _=view.update(cx,|v,cx|{
                v.sharing.loading=None;
                if let Ok(Ok(data)) = result {
                    let poll=matches!(&data, Data::Owner(info,_) if info.invitations.iter().any(|i|i.email_status.as_ref().is_some_and(|s|s.as_str()=="sending")));
                    v.sharing.data=Some(data);
                    if poll{
                        let timer=cx.background_executor().timer(std::time::Duration::from_secs(3));
                        v.sharing.loading=Some(cx.spawn(async move|view,cx|{
                            timer.await;
                            let _=view.update(cx,|v,cx|v.load_sharing(cx));
                        }));
                    }
                } else {
                    v.sharing.data=None;
                    v.sharing.notice=Some("Couldn’t load the latest access. Check your connection and refresh.".into());
                }
                cx.notify();
            });
        }));
    }
    fn sharing_dialog(&mut self, place: Place, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.sharing.clear();
        self.sharing.query = input(String::new(), w, cx);
        if matches!(place, Place::Copy(..)) {
            self.sharing.limit = 6;
        }
        self.sharing.place = Some(place);
        if self.dialog == Some(Dialog::Sharing) {
            self.dialog_scroll = gpui_kit::ScrollHandle::new();
        } else {
            self.open(Dialog::Sharing, w, cx);
        }
        self.load_sharing(cx);
    }
    pub(super) fn share_current(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.share_target(&self.nav.current.id.clone(), w, cx);
    }
    pub(super) fn share_target(&mut self, key: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !key.starts_with("shared/")
            && self
                .catalog
                .items
                .get(key)
                .is_some_and(|i| i.kind.is_some())
        {
            self.sharing_dialog(Place::Owner(key.to_owned()), w, cx);
        }
    }
    fn confirm_share(&mut self, prompt: impl Into<String>, name: &'static str, args: Value) {
        self.sharing.confirm = Some(Confirm {
            prompt: prompt.into(),
            name,
            args,
        });
        self.sharing.notice = None;
        self.dialog_scroll
            .set_offset(gpui_kit::point(px(0.), px(0.)));
        self.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
    }
    fn access_change(
        &mut self,
        name: &'static str,
        args: Value,
        w: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.library.offline || self.sharing.sending.is_some() {
            return;
        }
        let Some(remote) = self.library.artwork.clone() else {
            return;
        };
        let place = self.sharing.place.clone();
        let job = remote
            .runtime
            .spawn(async move { online(&remote.api, name, args).await });
        self.sharing.notice = None;
        self.sharing.confirm = None;
        self.sharing.sending=Some(cx.spawn_in(w,async move |view,cx|{
            let answer=job.await.unwrap_or_else(|_|Err("Couldn’t confirm the change.".into()));
            let _=view.update_in(cx,|v,w,cx|{
                v.sharing.sending=None;
                v.send(Action::ReloadInbox);
                if v.sharing.place==place{
                    let ok=answer.is_ok();
                    let note=match answer{
                        Ok(data) if name=="share.copy"=>format!("Copied · {} albums added, {} reused. The original stays in Shared with me.",data["albums"],data["reused"]),
                        Ok(_) if name=="share.revokePerson"=>"Stopped sharing. Their shares with you stay.".into(),
                        Ok(_) if name=="people.remove"=>"Removed from People. Existing access stays.".into(),
                        Ok(data) if name=="share.invite"&&data["emailing"]==false=>format!("Already invited · {}. No new email sent.",if data["role"]=="edit"{"Can edit"}else{"Can view"}),
                        Ok(_) if name=="share.invite"=>"Invitation created.".into(),
                        Ok(_)=>"Saved.".into(),
                        Err(reason)=>reason
                    };
                    if ok {
                        v.sharing.query.update(cx,|f,cx|f.set_value("",w,cx));
                        v.sharing.can_edit=false;
                        if matches!(name,"share.copy"|"people.remove"){v.close(w,cx);}
                        v.load_sharing(cx);
                    }
                    if v.sharing.place.is_none(){v.message=Some(note);}else{v.sharing.notice=Some(note);}
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    pub(super) fn sharing_body(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let m = &self.sharing;
        body = body.max_w(px(840.));
        if self.library.demo.is_some() {
            return body.child(muted("Sign in to share your collection."));
        }
        if self.library.offline {
            return body.child(muted("Reconnect to check access."));
        }
        if let Some(note) = &m.notice {
            body = body.child(muted(note));
        }
        if let Some(c) = &m.confirm {
            let args = c.args.clone();
            let name = c.name;
            return body.child(title(&c.prompt)).child(
                line()
                    .child(press("cancel-grant", "Cancel", cx, |v, _, _| {
                        v.sharing.confirm = None;
                    }))
                    .child(press("confirm-grant", "Confirm", cx, move |v, w, cx| {
                        v.access_change(name, args.clone(), w, cx);
                    })),
            );
        }
        if m.sending.is_some() {
            return body.child(muted("Saving…"));
        }
        if m.loading.is_none() && (m.data.is_none() || self.dialog != Some(Dialog::Sharing)) {
            body = body.child(line().justify_end().child(press(
                "refresh-access",
                "Refresh",
                cx,
                |v, _, cx| {
                    v.sharing.notice = None;
                    v.load_sharing(cx);
                },
            )));
        }
        match &m.data {
            Some(Data::Owner(settings, people)) => {
                self.owner_controls(body, settings, people.as_ref(), cx)
            }
            Some(Data::Profile(profile)) => Self::profile(body, profile, cx),
            Some(Data::People(people)) => self.people(body, people, cx),
            Some(Data::Invitations(rows)) => Self::invitations(body, rows, cx),
            Some(Data::Shared(rows)) => self.shared_rows(body, rows, cx),
            Some(Data::Preview(preview)) => self.copy_share(body, preview, cx),
            None if m.loading.is_some() => body.child(muted("Checking access…")),
            None => body,
        }
    }
}
