//! DS-142 and DS-143. Only preferences use the optimistic queue. Account,
//! review and administration commands require a current server response.
mod account;
mod admin;
mod download;
mod preferences;
mod profile;
mod reviews;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub use tests::live;

use super::{
    Workspace,
    controls::{avatar, block, column, line, muted, press, title},
    editor::input,
    page, sharing,
};
use crate::{backend, startup::Action, style};
use gpui_cn::{Input, InputState};
use gpui_kit::{App, Div, Entity, Task, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use tonaris_sync::{Client, core::wire};

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub(super) enum Area {
    #[default]
    Preferences,
    Profile,
    Fields,
    Data,
    Connections,
    Account,
    Queue,
    Approval(String),
    Proposal(String),
    Admissions,
    Members,
    Operations,
}
const SECTIONS: [Area; 6] = [
    Area::Preferences,
    Area::Profile,
    Area::Fields,
    Area::Data,
    Area::Connections,
    Area::Account,
];
const ADMIN: [Area; 3] = [Area::Admissions, Area::Members, Area::Operations];

enum Content {
    Local,
    Profile(profile::Profile),
    Connections(Vec<wire::Connection>, wire::Approvals),
    Account(wire::Account, Vec<wire::Passkey>, wire::EmailChange),
    Queue(wire::Approvals),
    Approval(Box<wire::Approval>),
    Proposal(wire::Proposal),
    Admissions(wire::Admissions),
    Members(wire::Members),
    Operations(wire::Operations),
}
impl Area {
    fn sections(&self) -> &'static [Self] {
        if self.route() == "admin" {
            &ADMIN
        } else {
            &SECTIONS
        }
    }
    const fn label(&self) -> &'static str {
        match self {
            Self::Preferences => "Preferences",
            Self::Profile => "Profile",
            Self::Fields => "Custom fields",
            Self::Data => "Data",
            Self::Connections => "Connections",
            Self::Account => "Account",
            Self::Queue => "Pending approvals",
            Self::Approval(_) => "Review request",
            Self::Proposal(_) => "Proposed changes",
            Self::Admissions => "Admissions",
            Self::Members => "Members",
            Self::Operations => "Operations",
        }
    }
    const fn route(&self) -> &'static str {
        match self {
            Self::Admissions | Self::Members | Self::Operations => "admin",
            Self::Queue | Self::Approval(_) | Self::Proposal(_) => "approvals",
            _ => "settings",
        }
    }
    const fn local(&self) -> bool {
        matches!(self, Self::Preferences | Self::Data | Self::Fields)
    }
    fn failure(&self, error: &anyhow::Error) -> &'static str {
        let status = error
            .downcast_ref::<reqwest::Error>()
            .and_then(reqwest::Error::status);
        match (self, status.map(|s| s.as_u16())) {
            (Self::Approval(_), Some(403)) => "This request belongs to another account.",
            (Self::Approval(_), Some(404)) => "There is no such request.",
            (Self::Proposal(_), Some(403 | 404 | 410)) => {
                "This proposal has expired or is unavailable."
            }
            _ => {
                "Couldn’t open this page. Check the connection and that you’re using the right account."
            }
        }
    }
    async fn read(&self, api: &Client) -> anyhow::Result<Content> {
        use backend::read;
        Ok(match self {
            Self::Profile => Content::Profile(profile::Profile::read(api).await?),
            Self::Connections => {
                let (clients, approvals) =
                    tokio::try_join!(read(api, "/v1/connections"), read(api, "/v1/approvals"))?;
                Content::Connections(clients, approvals)
            }
            Self::Account => {
                let (account, keys, email) = tokio::try_join!(
                    read(api, "/v1/me"),
                    read(api, "/v1/account/passkeys"),
                    read(api, "/v1/account/email-change")
                )?;
                Content::Account(account, keys, email)
            }
            Self::Queue => Content::Queue(read(api, "/v1/approvals").await?),
            Self::Approval(id) => {
                Content::Approval(Box::new(read(api, &format!("/v1/approvals/{id}")).await?))
            }
            Self::Proposal(id) => {
                Content::Proposal(read(api, &format!("/v1/proposals/{id}")).await?)
            }
            Self::Admissions => Content::Admissions(read(api, "/v1/admin/admissions").await?),
            Self::Members => Content::Members(read(api, "/v1/admin/members").await?),
            Self::Operations => Content::Operations(read(api, "/v1/admin/operations").await?),
            _ => Content::Local,
        })
    }
}
enum Form {
    Normal,
    Rename(String),
    Delete,
    Recovery(String),
    Confirm(String, Call),
}
#[derive(Clone)]
struct Call {
    method: Method,
    path: String,
    args: Value,
    success: &'static str,
}
impl Call {
    fn new(method: Method, path: impl Into<String>, args: Value, success: &'static str) -> Self {
        Self {
            method,
            path: path.into(),
            args,
            success,
        }
    }
    fn post(path: impl Into<String>, args: Value, success: &'static str) -> Self {
        Self::new(Method::POST, path, args, success)
    }
    fn remove(path: String, success: &'static str) -> Self {
        Self::new(Method::DELETE, path, Value::Null, success)
    }
    async fn send(&self, api: &Client) -> Result<Value, String> {
        let mut req = api
            .request(self.method.clone(), &self.path)
            .map_err(|_| "Sign in again.")?
            .timeout(std::time::Duration::from_secs(30));
        if !self.args.is_null() {
            req = req.json(&self.args);
        }
        let uncertain = "Couldn’t confirm the change. Check the latest state before trying again.";
        let reply = api.execute(req).await.map_err(|_| uncertain)?;
        let status = reply.status();
        if status.as_u16() == 204 {
            return Ok(Value::Null);
        }
        let body = reply.json::<Value>().await.map_err(|_| uncertain)?;
        if status.is_success() {
            return Ok(body);
        }
        if self.path == "/v1/admin/operations/test-error" && status.as_u16() == 500 {
            return Ok(body);
        }
        Err(body["detail"]
            .as_str()
            .or_else(|| body["title"].as_str())
            .unwrap_or(uncertain)
            .into())
    }
}
pub(super) struct Settings {
    pub(super) area: Option<Area>,
    data: Option<Content>,
    loading: Option<Task<()>>,
    sending: Option<Task<()>>,
    clock: Option<Task<()>>,
    form: Form,
    notice: Option<String>,
    primary: Entity<InputState>,
    secondary: Entity<InputState>,
    query: Entity<InputState>,
    disconnect: bool,
    selected: BTreeSet<u64>,
    setup: usize,
    hue: Option<u64>,
    download: download::Download,
    profile_name: Option<String>,
    finder: profile::Finder,
    profile_saves: profile::Pending,
}
impl Settings {
    pub fn focused(&self, w: &Window, cx: &App) -> bool {
        use gpui_kit::Focusable as _;
        self.area.is_some()
            && [&self.primary, &self.secondary, &self.query]
                .iter()
                .any(|e| e.read(cx).focus_handle(cx).is_focused(w))
    }
    pub fn new(w: &mut Window, cx: &mut Context<'_, Workspace>, hue: Option<u64>) -> Self {
        Self {
            area: None,
            data: None,
            loading: None,
            sending: None,
            clock: None,
            form: Form::Normal,
            notice: None,
            primary: input(String::new(), w, cx),
            secondary: input(String::new(), w, cx),
            query: input(String::new(), w, cx),
            disconnect: false,
            selected: BTreeSet::new(),
            setup: 0,
            hue,
            download: download::Download::default(),
            profile_name: None,
            finder: profile::Finder::default(),
            profile_saves: profile::Pending::default(),
        }
    }
    fn reset(&mut self, w: &mut Window, cx: &mut Context<'_, Workspace>) {
        self.loading = None;
        self.data = None;
        self.clock = None;
        self.notice = None;
        self.form = Form::Normal;
        self.primary = input(String::new(), w, cx);
        self.secondary = input(String::new(), w, cx);
        self.query = input(String::new(), w, cx);
        self.finder = profile::Finder::default();
        self.selected.clear();
        self.disconnect = false;
    }
    fn value(&self, cx: &App) -> String {
        self.primary.read(cx).value().trim().to_owned()
    }
    fn other(&self, cx: &App) -> String {
        self.secondary.read(cx).value().trim().to_owned()
    }
    fn set_name(&mut self, me: &wire::Account) {
        self.profile_name = Some(me.display_name.as_ref().unwrap_or(&me.email).clone());
    }
    pub(super) const fn avatar_hue(&self) -> Option<u64> {
        self.hue
    }
    pub fn name<'a>(&'a self, original: &'a str) -> &'a str {
        self.profile_name.as_deref().unwrap_or(original)
    }
}
fn entry(field: &Entity<InputState>, label: &'static str) -> Div {
    column()
        .gap(px(5.))
        .child(muted(label))
        .child(Input::new(field).id(label).accessibility_label(label))
}
fn date(stamp: &str) -> String {
    stamp.get(..16).unwrap_or(stamp).replace('T', " ") + " UTC"
}
impl Workspace {
    pub(super) fn visit_settings(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let route = self.nav.current.id.as_str();
        if self
            .settings
            .area
            .as_ref()
            .is_some_and(|a| a.route() == route)
        {
            if self.settings.area == Some(Area::Profile) {
                self.find_favorites(cx);
            }
            return;
        }
        let area = match route {
            "settings" => Area::Preferences,
            "admin" if self.library.creator => Area::Admissions,
            "approvals" => Area::Queue,
            _ => {
                if self.settings.area.take().is_some() {
                    self.settings.reset(w, cx);
                    self.fields.settings = false;
                }
                return;
            }
        };
        self.select_area(area, w, cx);
    }
    pub(super) fn section_key(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if let Some(area) = key
            .parse::<usize>()
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| SECTIONS.get(i))
        {
            self.select_area(area.clone(), w, cx);
            return true;
        }
        false
    }
    pub(super) fn select_area(&mut self, area: Area, w: &mut Window, cx: &mut Context<'_, Self>) {
        if area.route() == "admin" && !self.library.creator {
            return;
        }
        if area.route() != self.nav.current.id {
            self.go(area.route(), w, cx);
        }
        if area.route() != self.nav.current.id {
            return;
        }
        self.settings.reset(w, cx);
        let local = area.local();
        self.fields.settings = area == Area::Fields;
        self.top();
        if self.fields.settings {
            self.field_settings(cx);
        }
        self.settings.area = Some(area);
        if local {
            self.settings.data = Some(Content::Local);
        } else {
            self.read_area(w, cx);
        }
        cx.notify();
    }
    fn top(&self) {
        self.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
    }
    fn read_area(&mut self, w: &Window, cx: &Context<'_, Self>) {
        let Some(area) = self.settings.area.clone() else {
            return;
        };
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline)
        else {
            return;
        };
        let job = remote
            .runtime
            .spawn(async move { area.read(&remote.api).await.map_err(|e| area.failure(&e)) });
        self.settings.loading = Some(cx.spawn_in(w, async move |view, cx| {
            let answer = job.await;
            let _ = view.update_in(cx, |v, w, cx| {
                v.settings.loading = None;
                match answer {
                    Ok(Ok(data)) => v.received_section(data, w, cx),
                    failure => {
                        v.settings.data = None;
                        let message = failure
                            .ok()
                            .and_then(Result::err)
                            .unwrap_or("Couldn’t open this page. Try again.");
                        v.settings.notice = Some(message.into());
                    }
                }
                cx.notify();
            });
        }));
    }
    fn received_section(&mut self, data: Content, w: &mut Window, cx: &mut Context<'_, Self>) {
        match &data {
            Content::Profile(profile) => {
                let name = profile.me.display_name.clone().unwrap_or_default();
                let about = profile.me.about.clone().unwrap_or_default();
                self.settings.primary = input(name, w, cx);
                self.settings.secondary = input(about, w, cx);
                self.settings.hue = profile.me.avatar_hue;
                self.settings.set_name(&profile.me);
                self.settings.watch_profile(w, cx);
            }
            Content::Account(account, ..) => self.settings.set_name(account),
            Content::Approval(_)
            | Content::Proposal(_)
            | Content::Queue(_)
            | Content::Connections(..) => self.start_clock(cx),
            _ => (),
        }
        self.settings.data = Some(data);
    }
    pub(super) fn inbox_settings(&mut self) {
        if let Some(Content::Queue(q) | Content::Connections(_, q)) = &mut self.settings.data
            && let Some(fresh) = self
                .library
                .inbox
                .as_ref()
                .and_then(|inbox| inbox.approvals.as_ref())
        {
            q.clone_from(fresh);
        }
    }
    fn ask(&mut self, prompt: String, call: Call) {
        self.settings.form = Form::Confirm(prompt, call);
        self.top();
    }
    fn run_call(&mut self, call: Call, w: &Window, cx: &mut Context<'_, Self>) {
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline && self.settings.sending.is_none())
        else {
            return;
        };
        let area = self.settings.area.clone();
        let notice = call.success;
        let job = remote
            .runtime
            .spawn(async move { call.send(&remote.api).await });
        self.settings.sending = Some(cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .unwrap_or_else(|_| Err("The request was interrupted.".into()));
            let _ = view.update_in(cx, |v, w, cx| {
                v.settings.sending = None;
                v.send(Action::ReloadInbox);
                if v.settings.area == area {
                    v.top();
                    match result {
                        Ok(_) => {
                            v.settings.reset(w, cx);
                            v.settings.notice = Some(notice.into());
                            v.read_area(w, cx);
                        }
                        Err(message) => {
                            v.settings.notice = Some(message);
                            v.settings.form = Form::Normal;
                        }
                    }
                }
                cx.notify();
            });
        }));
        self.settings.notice = None;
        cx.notify();
    }
    fn settings_content(&self, area: &Area, cx: &Context<'_, Self>) -> Div {
        let m = &self.settings;
        let mut body = column().gap(px(14.)).max_w(px(620.));
        if !area.local() && (self.library.demo.is_some() || self.library.offline) {
            return body.child(muted(if self.library.offline {
                "Reconnect to manage this section."
            } else {
                "Sign in to manage this section."
            }));
        }
        if let Some(message) = &m.notice {
            body = body.child(muted(message));
        }
        if m.sending.is_some() && !area.local() {
            return body.child(muted("Saving…"));
        }
        if let Form::Confirm(question, call) = &m.form {
            let action = call.clone();
            return body.child(title(question)).child(
                line()
                    .child(press("cancel-action", "Cancel", cx, |v, _, _| {
                        v.settings.form = Form::Normal;
                    }))
                    .child(press("confirm-action", "Confirm", cx, move |v, w, cx| {
                        v.run_call(action.clone(), w, cx);
                    })),
            );
        }
        match &m.data {
            Some(Content::Local) => match area {
                Area::Fields => self.definitions(body, cx),
                Area::Data => self.data_view(body, cx),
                _ => self.preferences(body, cx),
            },
            Some(Content::Profile(p)) => self.profile_view(body, p, cx),
            Some(Content::Connections(clients, q)) => self.connections(body, clients, q, cx),
            Some(Content::Queue(q)) => self.pending(body, q, cx),
            Some(Content::Proposal(p)) => self.proposal(body, p, cx),
            Some(Content::Approval(a)) => Self::approval(body, a, cx),
            Some(Content::Account(a, keys, email)) => self.account_view(body, a, keys, email, cx),
            Some(Content::Admissions(a)) => self.admissions(body, a, cx),
            Some(Content::Members(members)) => self.members(body, members, cx),
            Some(Content::Operations(ops)) => Self::operations(body, ops, cx),
            None if m.loading.is_some() => body.child(muted("Loading…")),
            None => body.child(press("retry-area", "Try again", cx, |v, w, cx| {
                v.read_area(w, cx);
            })),
        }
    }
    fn tabs(area: &Area, cx: &Context<'_, Self>) -> impl IntoElement {
        let sections = area.sections();
        let mut tabs = line()
            .id("settings-tabs")
            .role(gpui_kit::Role::TabList)
            .aria_label("Sections")
            .flex_shrink_0()
            .gap(px(16.))
            .h(px(36.))
            .px(px(24.))
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE));
        for (i, a) in sections.iter().enumerate() {
            let active = a == area;
            tabs = tabs.child(
                div()
                    .id(a.label())
                    .role(gpui_kit::Role::Tab)
                    .aria_label(a.label())
                    .aria_selected(active)
                    .flex()
                    .items_center()
                    .h_full()
                    .border_b_1()
                    .border_color(rgb(if active {
                        style::FOCUS
                    } else {
                        style::BG_PANEL
                    }))
                    .text_color(rgb(if active {
                        style::FG_PRIMARY
                    } else {
                        style::FG_SECONDARY
                    }))
                    .cursor_pointer()
                    .hover(|d| d.text_color(rgb(style::FG_PRIMARY)))
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .child(a.label())
                    .on_key_down(cx.listener(move |v, e: &gpui_kit::KeyDownEvent, w, cx| {
                        let target = match e.keystroke.key.as_str() {
                            "right" if i + 1 < sections.len() => {
                                w.focus_next(cx);
                                i + 1
                            }
                            "left" if i > 0 => {
                                w.focus_prev(cx);
                                i - 1
                            }
                            "left" | "right" => {
                                cx.stop_propagation();
                                return;
                            }
                            _ => return,
                        };
                        cx.stop_propagation();
                        v.select_area(sections[target].clone(), w, cx);
                    }))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if !active {
                            v.select_area(a.clone(), w, cx);
                        }
                    }))
                    .test_support(),
            );
        }
        tabs.test_support()
    }
    pub(super) fn section_list(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(area) = &self.settings.area else {
            return body;
        };
        for a in area.sections() {
            let active = a == area;
            body = body.child(
                super::toolbar::button(a.label())
                    .px(px(8.))
                    .justify_start()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .font_weight(gpui_kit::FontWeight::NORMAL)
                    .text_color(rgb(style::FG_PRIMARY))
                    .aria_selected(active)
                    .child(
                        style::icon("Check", style::FG_PRIMARY)
                            .size(px(14.))
                            .when(!active, |d| d.opacity(0.)),
                    )
                    .child(a.label())
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.close(w, cx);
                        if !active {
                            v.select_area(a.clone(), w, cx);
                        }
                    }))
                    .test_support(),
            );
        }
        body
    }
    pub(super) fn settings_pane(&self, width: f32, cx: &Context<'_, Self>) -> Div {
        let Some(area) = self.settings.area.as_ref() else {
            return div();
        };
        let narrow = width < if area.route() == "admin" { 340. } else { 560. };
        let inset = px(if narrow { 16. } else { 24. });
        let sections = area.route() != "approvals";
        let mut header = line()
            .h(px(48.))
            .px(inset)
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE));
        let name = title(area.label())
            .text_size(px(14.))
            .text_color(rgb(style::FG_PRIMARY));
        header = if narrow && sections {
            header.child(super::anchored_control(
                &self.sections_anchor,
                super::toolbar::button("sections")
                    .aria_label(format!("{}, choose section", area.label()))
                    .aria_expanded(self.dialog == Some(super::Dialog::Sections))
                    .gap(px(6.))
                    .child(name)
                    .child(style::icon("ChevronDown", style::FG_SECONDARY))
                    .on_click(cx.listener(|v, _, w, cx| v.open(super::Dialog::Sections, w, cx)))
                    .test_support(),
            ))
        } else {
            header.child(name)
        };
        column()
            .gap_0()
            .flex_1()
            .h_full()
            .child(header)
            .when(sections && !narrow, |pane| pane.child(Self::tabs(area, cx)))
            .child(
                div()
                    .id("settings-page")
                    .role(gpui_kit::Role::Group)
                    .aria_label(area.label())
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(div().p(inset).child(self.settings_content(area, cx))),
            )
    }
}
