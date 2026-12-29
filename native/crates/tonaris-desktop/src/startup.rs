use crate::{
    active_share::{Active, SharedCopy, root},
    auth::{Auth, Fault, Identity, Result},
    backend::{DemoBackend, DesktopBackend, LiveBackend},
    oauth::Login,
    sleeves,
    vault::Vault,
};
use std::{
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch},
    task,
    time::{interval, sleep},
};
use tokio_util::sync::CancellationToken;
use tonaris_sync::{
    CollectionSnapshot, Paths, Session, Status, Store, api_origin, core::wire::Mutation,
};

pub struct Options {
    pub api: String,
    pub web: String,
    pub demo: bool,
    pub smoke: bool,
    pub preset: Option<(u16, u16)>,
}
impl Options {
    pub fn parse() -> anyhow::Result<Self> {
        let mut args = std::env::args().skip(1);
        let mut api =
            std::env::var("TONARIS_API_URL").unwrap_or_else(|_| "https://api.tonaris.app".into());
        let mut web =
            std::env::var("TONARIS_WEB_URL").unwrap_or_else(|_| "https://tonaris.app".into());
        let mut demo = false;
        let mut smoke = false;
        let mut preset = None;
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--api-url" => {
                    api = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--api-url needs an origin"))?;
                }
                "--web-url" => {
                    web = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--web-url needs an origin"))?;
                }
                "--demo" => demo = true,
                "--smoke" => smoke = true,
                "--compact" => preset = Some((960, 680)),
                "--wide" => preset = Some((1728, 1080)),
                _ => anyhow::bail!(
                    "Expected --demo, --compact, --wide, --smoke, --api-url or --web-url"
                ),
            }
        }
        Ok(Self {
            api: api_origin(&api)?,
            web: api_origin(&web)?,
            demo,
            smoke,
            preset,
        })
    }
}

#[derive(Clone)]
pub enum Screen {
    Starting,
    Welcome(Option<Fault>),
    Waiting,
    Retry(Fault),
    Update(String),
    Terms,
    Discard,
    Deletion(crate::deletion::Status),
    Library(Library),
}

pub struct Endpoints {
    pub feedback: Option<String>,
    pub web: String,
    pub origin: String,
}
#[derive(Clone)]
pub struct Remote {
    pub endpoints: Arc<Endpoints>,
    pub api: tonaris_sync::Client,
    pub images: Arc<tonaris_sync::Artwork>,
    pub runtime: tokio::runtime::Handle,
}
#[derive(Clone)]
pub struct Library {
    pub share: Option<SharedCopy>,
    pub refused: Option<Arc<Vec<String>>>,
    pub name: String,
    pub avatar_hue: Option<u64>,
    pub artwork: Option<Remote>,
    pub copy: Arc<CollectionSnapshot>,
    pub demo: Option<Arc<tonaris_sync::core::wire::SharedSnapshot>>,
    pub offline: bool,
    pub creator: bool,
    pub inbox: Option<Arc<crate::navigation::Inbox>>,
}
impl Library {
    pub fn shared(&self, route: &str) -> Option<&Arc<CollectionSnapshot>> {
        let share = self.share.as_ref()?;
        (share.root == root(route)? && share.readable()).then_some(&share.copy)
    }
    pub fn demo(b: &DemoBackend) -> Self {
        Self {
            share: None,
            refused: None,
            name: sleeves::NAME.into(),
            avatar_hue: None,
            artwork: None,
            copy: b.subscribe().borrow().clone(),
            demo: Some(b.shared.clone()),
            offline: false,
            creator: false,
            inbox: Some(Arc::default()),
        }
    }
}
#[derive(Clone)]
pub enum Action {
    SignIn,
    Again,
    Cancel,
    Retry,
    SignOut,
    SignOutWithDraft,
    DeleteAccount(String, mpsc::UnboundedSender<String>),
    Discard,
    Agree,
    Terms,
    Privacy,
    Download,
    Help,
    Feedback(String),
    RecoveryHelp,
    NewKey,
    Edit(Vec<Mutation>),
    RecordUndo(serde_json::Value, bool, mpsc::UnboundedSender<bool>),
    ResolveShare(
        String,
        tonaris_sync::Resolution,
        mpsc::UnboundedSender<bool>,
    ),
    Resolve(tonaris_sync::Resolution, mpsc::UnboundedSender<bool>),
    ReplaceAttempt(String, Option<Vec<Mutation>>),
    CaptureAnswer(String, Box<Mutation>),
    Remember(tonaris_sync::Device),
    ReloadInbox,
    OpenShare(Option<String>),
    EditShare(String, Vec<Mutation>),
    ForShare(String, Box<Self>),
}

pub struct WindowState {
    pub actions: mpsc::UnboundedSender<Action>,
    pub screens: watch::Receiver<Screen>,
}
struct Controller {
    deletion: Option<crate::deletion::Token>,
    actions: mpsc::UnboundedReceiver<Action>,
    screens: watch::Sender<Screen>,
    options: Options,
}

impl WindowState {
    pub fn start(
        runtime: &tokio::runtime::Runtime,
        options: Options,
    ) -> Result<(Self, task::JoinHandle<()>)> {
        let (actions, inbox) = mpsc::unbounded_channel();
        let demo = if options.demo {
            Some(DemoBackend::open()?)
        } else {
            None
        };
        let initial = demo
            .as_ref()
            .map_or(Screen::Starting, |b| Screen::Library(Library::demo(b)));
        let (out, screens) = watch::channel(initial);
        let controller = Controller {
            deletion: None,
            actions: inbox,
            screens: out,
            options,
        };
        let task = runtime.spawn(async move {
            if let Some(backend) = demo {
                controller.demo(backend).await;
            } else {
                controller.live().await;
            }
        });
        Ok((Self { actions, screens }, task))
    }
}
pub fn launch(url: &str) -> bool {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
async fn open(url: String) -> Result<()> {
    if !task::spawn_blocking(move || launch(&url))
        .await
        .map_err(|_| Fault::Browser)?
    {
        return Err(Fault::Browser);
    }
    Ok(())
}

impl Controller {
    fn show(&self, s: Screen) {
        self.screens.send_replace(s);
    }

    async fn demo(mut self, mut backend: DemoBackend) {
        while let Some(action) = self.next().await {
            if let Action::Edit(items) = action {
                if backend.edit(items).await.is_err() {
                    self.show(Screen::Retry(Fault::Local));
                    continue;
                }
                self.show(Screen::Library(Library::demo(&backend)));
            }
        }
    }

    async fn next(&mut self) -> Option<Action> {
        loop {
            let url = match self.actions.recv().await? {
                Action::Feedback(link) => link,
                Action::RecoveryHelp => format!("{}/help/recovery", self.options.web),
                Action::NewKey => format!("{}/settings/account", self.options.web),
                Action::Help => format!("{}/help", self.options.web),
                Action::Terms => format!("{}/terms", self.options.web),
                Action::Privacy => format!("{}/privacy", self.options.web),
                Action::Download => "https://github.com/zunh-dev/tonaris/releases/latest".into(),
                other => return Some(other),
            };
            if open(url).await.is_err() {
                self.show(Screen::Retry(Fault::Browser));
            }
        }
    }

    async fn login(&mut self, auth: &Auth) -> Result<()> {
        let login = Login::start(&auth.origin).await?;
        let url = login.url.to_string();
        self.show(Screen::Waiting);
        let cancel = CancellationToken::new();
        let finish = login.finish(auth, &cancel);
        tokio::pin!(finish);
        let mut opening = Some(tokio::spawn(open(url.clone())));
        loop {
            tokio::select! {
                biased;
                action=self.next()=>match action {
                    Some(Action::Again) if opening.is_none()=>opening=Some(tokio::spawn(open(url.clone()))),
                    Some(Action::Cancel)|None=>{cancel.cancel();return finish.await;},
                    _=>(),
                },
                result=&mut finish=>return result,
                result=async {if let Some(job)=&mut opening{job.await.map_err(|_|Fault::Browser)?}else{std::future::pending().await}}=>{
                    opening=None;
                    result?;
                }
            }
        }
    }

    async fn live(mut self) {
        let api = self.options.api.clone();
        let _instance = loop {
            match Paths::system(&api, "desktop").and_then(|paths| paths.lock_desktop()) {
                Ok(lock) => break lock,
                Err(error) => {
                    let fault = if error.is::<std::fs::TryLockError>() {
                        Fault::AlreadyRunning
                    } else {
                        Fault::Local
                    };
                    self.show(Screen::Retry(fault));
                    if self.next().await.is_none() {
                        return;
                    }
                }
            }
        };
        let mut notice = None;
        let auth = loop {
            match Auth::new(&api, Vault::System(api.clone())) {
                Ok(auth) => break auth,
                Err(error) => {
                    self.show(Screen::Retry(error));
                    if self.next().await.is_none() {
                        return;
                    }
                }
            }
        };
        while !self.actions.is_closed() {
            match self.attempt(&auth, notice.take()).await {
                Ok(()) | Err(Fault::Cancelled) => (),
                Err(Fault::Expired) => {
                    let _ = auth.sign_out().await;
                    notice = Some(Fault::Expired);
                }
                Err(Fault::Revoke) => notice = Some(Fault::Revoke),
                Err(error) => {
                    self.show(Screen::Retry(error));
                    self.next().await;
                }
            }
        }
    }

    async fn attempt(&mut self, auth: &Arc<Auth>, notice: Option<Fault>) -> Result<()> {
        self.show(Screen::Starting);
        let saved = auth.restore().await?;
        let minimum = auth.minimum().await;
        if let Ok(Some(version)) = minimum {
            self.show(Screen::Update(version));
            self.next().await;
            return Ok(());
        }
        if !saved {
            self.show(Screen::Welcome(
                notice.or_else(|| minimum.as_ref().err().copied()),
            ));
            if !matches!(self.next().await, Some(Action::SignIn)) {
                return Ok(());
            }
            self.login(auth).await?;
            self.show(Screen::Starting);
            if let Some(required) = auth.minimum().await? {
                self.show(Screen::Update(required));
                self.next().await;
                return Ok(());
            }
        }
        let previous = auth.identity().await;
        let client = auth.client()?;
        let check = match minimum {
            Err(error) if saved => Err(error),
            _ => auth.account(&client, false).await,
        };
        let (mut who, offline) = match check {
            Ok(who) => (who, false),
            Err(Fault::Offline) => (
                previous.filter(|who| who.admitted).ok_or(Fault::Offline)?,
                true,
            ),
            Err(Fault::Expired) => {
                if let Some(who) = previous {
                    paths(auth, &who)?.clear().map_err(|_| Fault::Local)?;
                }
                return Err(Fault::Expired);
            }
            Err(other) => return Err(other),
        };
        let account = paths(auth, &who)?;
        while !who.admitted {
            self.show(Screen::Terms);
            match self.next().await {
                Some(Action::Agree) => who = auth.account(&client, true).await?,
                Some(Action::SignOut) if self.confirm(&account, false).await? => {
                    return sign_out(auth, account).await;
                }
                None => return Ok(()),
                _ => (),
            }
        }
        let local = account.clone();
        let store = task::spawn_blocking(move || Store::open(local, None))
            .await
            .map_err(|_| Fault::Local)?
            .map_err(|_| Fault::Local)?;
        let mut backend = if offline {
            if store.snapshot().seq.is_none() {
                return Err(Fault::Offline);
            }
            LiveBackend::Offline(Box::new(store))
        } else {
            LiveBackend::Connected(Session::start(client, store).map_err(|_| Fault::Local)?)
        };
        let result = self
            .collection(auth, &who, &account, &mut backend, offline)
            .await;
        let ending = matches!(result, Ok(true) | Err(Fault::Expired));
        match backend {
            LiveBackend::Connected(session) => session.stop().await,
            LiveBackend::Offline(store) => drop(store),
        }
        if ending {
            let cleared = sign_out(auth, account).await;
            if let Some(token) = self.deletion.take() {
                self.follow_deletion(&auth.origin, &token).await;
                if !matches!(cleared, Err(Fault::Revoke)) {
                    cleared?;
                }
            } else {
                cleared?;
            }
        }
        result.map(|_| ())
    }

    async fn follow_deletion(&mut self, api: &str, token: &crate::deletion::Token) {
        use crate::deletion::{Status as Phase, progress};
        let mut retry = false;
        while !self.actions.is_closed() {
            let status = progress(api, token, retry).await.unwrap_or(Phase::Unknown);
            self.show(Screen::Deletion(status));
            if status == Phase::Deleting {
                retry = false;
                sleep(Duration::from_secs(1)).await;
                continue;
            }
            loop {
                match self.next().await {
                    Some(Action::Retry) => break,
                    Some(Action::Cancel) | None => return,
                    // Window focus and navigation events from before sign-out
                    // must not discard the only copy of the progress token.
                    _ => (),
                }
            }
            retry = status == Phase::Failed;
        }
    }

    fn remote(
        &self,
        auth: &Auth,
        api: &tonaris_sync::Client,
        images: &Arc<tonaris_sync::Artwork>,
    ) -> Remote {
        Remote {
            endpoints: Arc::new(Endpoints {
                feedback: auth.feedback.get().cloned(),
                origin: auth.origin.clone(),
                web: self.options.web.clone(),
            }),
            api: api.clone(),
            images: images.clone(),
            runtime: tokio::runtime::Handle::current(),
        }
    }
    async fn collection(
        &mut self,
        auth: &Arc<Auth>,
        who: &Identity,
        account: &Paths,
        backend: &mut LiveBackend,
        offline: bool,
    ) -> Result<bool> {
        let mut copies = backend.subscribe();
        let mut refresh = interval(Duration::from_secs(30));
        refresh.tick().await;
        let client = auth.client()?;
        let cache = Arc::new(
            tonaris_sync::Artwork::new(client.clone(), account, 512 * 1024 * 1024)
                .map_err(|_| Fault::Local)?,
        );
        let mut inbox = None;
        let mut fetching = None;
        let mut reload = true;
        let mut references = None;
        let mut active: Option<Active> = None;
        let mut drains = crate::active_share::Drains::default();
        let mut refused = None;
        loop {
            let copy = copies.borrow_and_update().clone();
            if copy.status == Status::SignedOut {
                return Err(Fault::Expired);
            }
            let current = copy.all("reference").ok();
            if references != current || copy.status != Status::Live {
                references = current;
                Active::stop(&mut active).await;
                drains.clear().await;
                inbox = None;
                fetching = None;
                reload = true;
            }
            if copy.status == Status::Live && reload && fetching.is_none() {
                reload = false;
                fetching = Some(Box::pin(crate::backend::inbox(&client)));
            }
            self.show(Screen::Library(Library {
                share: active.as_mut().map(Active::current),
                refused: refused.clone(),
                name: who.name.clone(),
                avatar_hue: who.avatar_hue,
                artwork: Some(self.remote(auth, &client, &cache)),
                creator: who.creator,
                inbox: inbox.clone(),
                copy: copy.clone(),
                demo: None,
                offline: offline || copy.status == Status::Reconnecting,
            }));
            tokio::select! {
                action=self.next()=>match action{
                    Some(choice @ (Action::SignOut|Action::SignOutWithDraft)) if self.confirm(account,matches!(choice,Action::SignOutWithDraft)).await?=>return Ok(true),
                    Some(Action::DeleteAccount(email,reply)) if !offline && !who.creator=>match crate::deletion::begin(&client,&email).await{
                        Ok(token)=>{self.deletion=Some(token);self.show(Screen::Deletion(crate::deletion::Status::Deleting));return Ok(true);}
                        Err(message)=>{let _=reply.send(message);}
                    },
                    Some(Action::RecordUndo(body,done,reply))=>{let _=reply.send(backend.record_undo(body,done).await.is_ok());},
                    Some(Action::ResolveShare(root,choice,reply))=>if let Some(a)=&active {let _=reply.send(a.resolve(&root,choice).await.unwrap_or(false));},
                    Some(Action::Resolve(choice,reply))=>{let _=reply.send(backend.resolve(choice).await.unwrap_or(false));},
                    Some(Action::ReplaceAttempt(old,items))=>backend.replace_attempt(old,items).await.map_err(|_|Fault::Local)?,
                    Some(Action::CaptureAnswer(old,next))=>backend.capture_answer(old,*next).await.map_err(|_|Fault::Local)?,
                    Some(Action::Edit(items))=>backend.edit(items).await.map_err(|_|Fault::Local)?,
                    Some(Action::Remember(device))=>backend.remember(device).await.map_err(|_|Fault::Local)?,
                    Some(Action::ReloadInbox)=>reload=true,
                    Some(Action::OpenShare(target))=>{
                        drains.put(&mut active).await;
                        if let Some(root)=target && copy.status==Status::Live &&
                            references.as_ref().is_some_and(|rows|rows.iter().any(|r|r["containerId"]==root)){
                            active=drains.open(account.clone(),client.clone(),root).await;
                        }
                    }
                    Some(Action::ForShare(root,action))=>{
                        if let Some(lines)=Active::write(active.as_ref(),&root,*action).await.map_err(|_|Fault::Local)?{refused=Some(Arc::new(lines));}
                    }
                    Some(Action::EditShare(root,items))=>{
                        if let Some(lines)=Active::write(active.as_ref(),&root,Action::Edit(items)).await.map_err(|_|Fault::Local)?{refused=Some(Arc::new(lines));}
                    }
                    Some(Action::Retry)|None=>return Ok(false),
                    _=>(),
                },
                next=async{match &mut fetching{Some(job)=>job.await,None=>std::future::pending().await}}=>{
                    fetching=None;
                    inbox=Some(Arc::new(next));
                }
                ()=sleep(Duration::from_millis(150)),if !drains.empty()=>drains.sweep().await,
                ()=Active::next(&mut active)=>(),
                result=copies.changed()=>result.map_err(|_|Fault::Local)?,
                _=refresh.tick(),if !offline=>{
                    reload=true;
                    match auth.keep_alive().await{
                        Err(e) if e!=Fault::Offline=>return Err(e),
                        _=>(),
                    }
                }
                ()=sleep(Duration::from_secs(8)),if offline=>{
                    if auth.minimum().await.is_ok(){return Ok(false);}
                }
            }
        }
    }

    async fn confirm(&mut self, account: &Paths, dirty: bool) -> Result<bool> {
        let local = account.clone();
        let pending = task::spawn_blocking(move || local.outstanding())
            .await
            .map_err(|_| Fault::Local)?
            .map_err(|_| Fault::Local)?;
        if !pending && !dirty {
            return Ok(true);
        }
        self.show(Screen::Discard);
        Ok(matches!(self.next().await, Some(Action::Discard)))
    }
}
fn paths(auth: &Auth, who: &Identity) -> Result<Paths> {
    Paths::system(&auth.origin, &who.id).map_err(|_| Fault::Local)
}
async fn sign_out(auth: &Auth, account: Paths) -> Result<()> {
    let (result, local) = tokio::join!(
        auth.sign_out(),
        task::spawn_blocking(move || account.clear())
    );
    local.map_err(|_| Fault::Local)?.map_err(|_| Fault::Local)?;
    result
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn stale_inbox_does_not_dismiss_deletion() -> anyhow::Result<()> {
        let (send, actions) = mpsc::unbounded_channel();
        let (screens, states) = watch::channel(Screen::Starting);
        let mut controller = Controller {
            deletion: None,
            actions,
            screens,
            options: Options {
                api: String::new(),
                web: String::new(),
                demo: false,
                smoke: false,
                preset: None,
            },
        };
        send.send(Action::ReloadInbox).map_err(|_| Fault::Local)?;
        let token = zeroize::Zeroizing::new("temporary".to_owned());
        let done = tokio::time::timeout(
            Duration::from_millis(100),
            controller.follow_deletion("", &token),
        )
        .await;
        assert!(matches!(
            *states.borrow(),
            Screen::Deletion(crate::deletion::Status::Unknown)
        ));
        assert!(done.is_err());
        Ok(())
    }
    use super::*;
    use serde_json::json;
    #[tokio::test]
    async fn offline_changes_require_confirmation_to_discard() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let url = "https://example.test";
        let paths = Paths::at(dir.path(), dir.path(), url, "local")?;
        let mut store = Store::open(paths.clone(), None)?;
        store.bootstrap(&include_bytes!("../assets/owned.json")[..])?;
        let auth = Auth::new(url, Vault::test())?;
        let who = Identity {
            id: "local".into(),
            name: "Robin".into(),
            avatar_hue: None,
            admitted: true,
            creator: false,
        };
        let (send, actions) = mpsc::unbounded_channel();
        let (screens, mut states) = watch::channel(Screen::Starting);
        let mut controller = Controller {
            deletion: None,
            actions,
            screens,
            options: Options {
                api: url.into(),
                web: url.into(),
                demo: false,
                smoke: false,
                preset: None,
            },
        };
        assert!(controller.confirm(&paths, false).await?);
        let id = store.snapshot().all("album")?[0]["id"].clone();
        let mut backend = LiveBackend::Offline(Box::new(store));
        let listen = controller.collection(&auth, &who, &paths, &mut backend, true);
        let work = async {
            states
                .wait_for(|s| matches!(s, Screen::Library(Library { offline: true, .. })))
                .await?;
            send.send(Action::SignOutWithDraft)
                .map_err(|_| Fault::Local)?;
            states.wait_for(|s| matches!(s, Screen::Discard)).await?;
            send.send(Action::Cancel).map_err(|_| Fault::Local)?;
            states.wait_for(|s| matches!(s, Screen::Library(_))).await?;
            let edit = serde_json::from_value(
                json!({"name":"album.update","mutationId":"local","args":{"id":id,"title":"Piano sketches"},"base":{"title":"Before"}}),
            )?;
            send.send(Action::Edit(vec![edit]))
                .map_err(|_| Fault::Local)?;
            send.send(Action::SignOut).map_err(|_| Fault::Local)?;
            states.wait_for(|s| matches!(s, Screen::Discard)).await?;
            send.send(Action::Cancel).map_err(|_| Fault::Local)?;
            states.wait_for(|s|matches!(s,Screen::Library(Library{copy,..}) if copy.search("album","piano sketches",8).is_ok_and(|r|r.0==1))).await?;
            send.send(Action::SignOut).map_err(|_| Fault::Local)?;
            states.wait_for(|s| matches!(s, Screen::Discard)).await?;
            send.send(Action::Discard).map_err(|_| Fault::Local)?;
            Ok::<_, anyhow::Error>(())
        };
        let (confirmed, edits) =
            tokio::time::timeout(Duration::from_secs(3), async { tokio::join!(listen, work) })
                .await?;
        edits?;
        assert!(confirmed?);
        drop(backend);
        assert!(paths.outstanding()?);
        sign_out(&auth, paths.clone()).await?;
        assert!(!paths.database(None).exists());
        Ok(())
    }
}
