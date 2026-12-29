use crate::{oauth::CLIENT, vault::Vault};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Mutex;
use tonaris_sync::{
    Bearer, Client,
    core::wire::{Account, DesktopVersion},
};
use zeroize::ZeroizeOnDrop;

pub type Result<T> = std::result::Result<T, Fault>;

/// Only fixed, reviewed text crosses from network and OS errors to the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Local,
    AlreadyRunning,
    Offline,
    Server,
    Cancelled,
    Timeout,
    Keyring,
    Expired,
    Browser,
    Terms,
    Revoke,
}

impl Fault {
    pub const fn message(self) -> &'static str {
        match self {
            Self::AlreadyRunning => {
                "Tonaris is already running for this server. Close the other window and try again."
            }
            Self::Local => {
                "Tonaris couldn’t open the local collection. Check your storage and try again."
            }
            Self::Offline => "Can’t reach Tonaris. Check your connection and try again.",
            Self::Server => "Tonaris couldn’t complete the request. Try again.",
            Self::Cancelled => "Sign-in cancelled.",
            Self::Timeout => "Sign-in timed out. Start again to open a new browser tab.",
            Self::Keyring if cfg!(target_os = "linux") => {
                "Unlock your keyring and check that Secret Service is running, then try again."
            }
            Self::Keyring => "Unlock your login keychain and allow Tonaris access, then try again.",
            Self::Expired => "Your sign-in expired. Sign in again to continue.",
            Self::Browser => "Couldn’t open the browser. Check your default browser and try again.",
            Self::Terms => "The terms have changed. Update Tonaris to review them.",
            Self::Revoke => {
                "Signed out here. Tonaris couldn’t confirm that the server ended this sign-in."
            }
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub const TERMS: &str = include_str!("../assets/terms.txt");
pub fn version() -> &'static str {
    TERMS.lines().next().unwrap_or_default()
}

#[derive(Deserialize, ZeroizeOnDrop)]
struct Reply {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

#[derive(Serialize, Deserialize, ZeroizeOnDrop)]
pub struct Grant {
    access: String,
    refresh: String,
    expires: u64,
    id: String,
    name: String,
    #[serde(default)]
    avatar_hue: Option<u64>,
    accepted: String,
}
impl Grant {
    fn issue(reply: &Reply) -> Self {
        Self {
            access: reply.access_token.clone(),
            refresh: reply.refresh_token.clone(),
            expires: now().saturating_add(reply.expires_in),
            id: String::new(),
            name: String::new(),
            avatar_hue: None,
            accepted: String::new(),
        }
    }
}

#[derive(Clone)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub avatar_hue: Option<u64>,
    pub admitted: bool,
    pub creator: bool,
}

#[derive(Default)]
struct State {
    grant: Option<Grant>,
    // If keychain storage failed after rotation, retry the write before using
    // the new credential. Never send the spent refresh token again.
    unsaved: bool,
}

pub struct Auth {
    pub origin: String,
    vault: Vault,
    http: reqwest::Client,
    state: Mutex<State>,
    pub feedback: std::sync::OnceLock<String>,
}
impl Auth {
    pub fn new(origin: &str, vault: Vault) -> Result<Arc<Self>> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(6))
            .build()
            .map_err(|_| Fault::Local)?;
        Ok(Arc::new(Self {
            origin: tonaris_sync::api_origin(origin).map_err(|_| Fault::Local)?,
            vault,
            http,
            state: Mutex::default(),
            feedback: std::sync::OnceLock::new(),
        }))
    }

    pub fn client(self: &Arc<Self>) -> Result<Client> {
        Ok(Client::new(&self.origin, String::new())
            .map_err(|_| Fault::Local)?
            .with_bearer(Arc::new(Provider(self.clone()))))
    }

    async fn persist(&self, state: &mut State) -> Result<()> {
        state.unsaved = true;
        match &state.grant {
            Some(grant) => self.vault.write(grant).await?,
            None => self.vault.remove().await?,
        }
        state.unsaved = false;
        Ok(())
    }

    pub async fn restore(&self) -> Result<bool> {
        let mut state = self.state.lock().await;
        if state.unsaved {
            self.persist(&mut state).await?;
        }
        if state.grant.is_none() {
            state.grant = self.vault.read().await?;
        }
        Ok(state.grant.is_some())
    }
    pub async fn identity(&self) -> Option<Identity> {
        let state = self.state.lock().await;
        let grant = state.grant.as_ref()?;
        if grant.id.is_empty() {
            return None;
        }
        let identity = Identity {
            id: grant.id.clone(),
            name: grant.name.clone(),
            avatar_hue: grant.avatar_hue,
            admitted: grant.accepted == version(),
            creator: false,
        };
        drop(state);
        Some(identity)
    }
    pub async fn minimum(&self) -> Result<Option<String>> {
        let response = self
            .http
            .get(format!("{}/v1/clients/desktop", self.origin))
            .send()
            .await
            .map_err(|_| Fault::Offline)?;
        let settings = response
            .error_for_status()
            .map_err(|_| Fault::Server)?
            .json::<DesktopVersion>()
            .await
            .map_err(|_| Fault::Server)?;
        if let Some(link) = settings.feedback_url
            && let Ok(url) = url::Url::parse(&link)
            && matches!(url.scheme(), "https" | "http")
            && url.has_host()
        {
            let _ = self.feedback.set(link);
        }
        let Some(minimum) = settings.minimum_version else {
            return Ok(None);
        };
        let running =
            semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| Fault::Local)?;
        let target = semver::Version::parse(&minimum).map_err(|_| Fault::Server)?;
        Ok((running < target).then_some(minimum))
    }

    async fn request(&self, fields: &[(&str, &str)]) -> Result<Reply> {
        let mut form = fields.to_vec();
        let resource = format!("{}/v1", self.origin);
        form.extend([("resource", resource.as_str()), ("client_id", CLIENT)]);
        let response = self
            .http
            .post(format!("{}/auth/oauth2/token", self.origin))
            .form(&form)
            .send()
            .await
            .map_err(|_| Fault::Offline)?;
        if matches!(
            response.status(),
            StatusCode::UNAUTHORIZED | StatusCode::BAD_REQUEST
        ) {
            return Err(Fault::Expired);
        }
        let reply = response
            .error_for_status()
            .map_err(|_| Fault::Server)?
            .json::<Reply>()
            .await
            .map_err(|_| Fault::Server)?;
        if reply.access_token.is_empty() || reply.refresh_token.is_empty() || reply.expires_in == 0
        {
            return Err(Fault::Server);
        }
        Ok(reply)
    }
    pub async fn exchange(&self, redirect: &str, code: &str, verifier: &str) -> Result<()> {
        let mut state = self.state.lock().await;
        let reply = self
            .request(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect),
            ])
            .await?;
        let grant = Grant::issue(&reply);
        if self.vault.write(&grant).await.is_err() {
            let _ = self.revoke(&grant.refresh).await;
            return Err(Fault::Keyring);
        }
        state.grant = Some(grant);
        state.unsaved = false;
        drop(state);
        Ok(())
    }

    async fn token(&self, rejected: Option<String>) -> Result<Option<String>> {
        let mut state = self.state.lock().await;
        if state.unsaved {
            self.persist(&mut state).await?;
        }
        let Some(current) = state.grant.as_mut() else {
            return Ok(None);
        };
        if rejected
            .as_ref()
            .is_some_and(|last| last != &current.access)
            || (rejected.is_none() && current.expires > now() + 90)
        {
            return Ok(Some(current.access.clone()));
        }
        let response = self
            .request(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", &current.refresh),
            ])
            .await;
        let reply = match response {
            Ok(reply) => reply,
            Err(Fault::Expired) => {
                state.grant = None;
                self.persist(&mut state).await?;
                return Ok(None);
            }
            Err(other) => return Err(other),
        };
        current.access.clone_from(&reply.access_token);
        current.refresh.clone_from(&reply.refresh_token);
        current.expires = now().saturating_add(reply.expires_in);
        let token = current.access.clone();
        self.persist(&mut state).await?;
        drop(state);
        Ok(Some(token))
    }
    pub async fn account(&self, client: &Client, agree: bool) -> Result<Identity> {
        let request = if agree {
            client
                .request(Method::POST, "/v1/me/terms")
                .map_err(|_| Fault::Expired)?
                .json(&serde_json::json!({"version":version()}))
        } else {
            client
                .request(Method::GET, "/v1/me")
                .map_err(|_| Fault::Expired)?
        };
        let response = client
            .execute(request.timeout(Duration::from_secs(10)))
            .await
            .map_err(|e| {
                if client.active() {
                    e.downcast_ref::<Fault>().copied().unwrap_or(Fault::Offline)
                } else {
                    Fault::Expired
                }
            })?;
        if response.status() == StatusCode::UNPROCESSABLE_ENTITY && agree {
            return Err(Fault::Terms);
        }
        let account = response
            .error_for_status()
            .map_err(|_| Fault::Server)?
            .json::<Account>()
            .await
            .map_err(|_| Fault::Server)?;
        let mut state = self.state.lock().await;
        let grant = state.grant.as_mut().ok_or(Fault::Expired)?;
        if !grant.id.is_empty() && grant.id != account.id {
            return Err(Fault::Expired);
        }
        let name = account.display_name.unwrap_or(account.email);
        let accepted = if account.terms_agreed { version() } else { "" };
        if grant.id != account.id
            || grant.name != name
            || grant.accepted != accepted
            || grant.avatar_hue != account.avatar_hue
        {
            grant.id.clone_from(&account.id);
            grant.name.clone_from(&name);
            grant.avatar_hue = account.avatar_hue;
            grant.accepted = accepted.into();
            self.persist(&mut state).await?;
        }
        drop(state);
        Ok(Identity {
            id: account.id,
            name,
            avatar_hue: account.avatar_hue,
            admitted: account.terms_agreed,
            creator: account.role == tonaris_sync::core::wire::AccountRole::Creator,
        })
    }

    async fn revoke(&self, refresh: &str) -> Result<()> {
        self.http
            .post(format!("{}/auth/oauth2/revoke", self.origin))
            .form(&[("client_id", CLIENT), ("token", refresh)])
            .timeout(Duration::from_secs(6))
            .send()
            .await
            .map_err(|_| Fault::Revoke)?
            .error_for_status()
            .map_err(|_| Fault::Revoke)?;
        Ok(())
    }

    pub async fn keep_alive(self: &Arc<Self>) -> Result<()> {
        let auth = self.clone();
        if tokio::spawn(async move { auth.token(None).await })
            .await
            .map_err(|_| Fault::Local)??
            .is_none()
        {
            return Err(Fault::Expired);
        }
        Ok(())
    }

    pub async fn sign_out(&self) -> Result<()> {
        let mut state = self.state.lock().await;
        let grant = state.grant.take();
        let cleared = self.persist(&mut state).await;
        drop(state);
        let remote = if let Some(grant) = grant {
            self.revoke(&grant.refresh).await
        } else {
            Ok(())
        };
        cleared.and(remote)
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}
impl std::error::Error for Fault {}

struct Provider(Arc<Auth>);
impl Bearer for Provider {
    fn token(
        &self,
        rejected: Option<String>,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<Option<String>>> + Send + '_>> {
        let auth = self.0.clone();
        Box::pin(async move {
            // A timed-out request must not cancel an in-flight rotation halfway through.
            Ok(tokio::spawn(async move { auth.token(rejected).await })
                .await
                .map_err(|_| Fault::Local)??)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::Login;
    use anyhow::Context as _;
    use tokio_util::sync::CancellationToken;

    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        net::TcpListener,
    };

    async fn attempt(
        server: &TcpListener,
        path: &str,
        status: u16,
        body: &str,
    ) -> anyhow::Result<String> {
        let (mut socket, _) =
            tokio::time::timeout(Duration::from_secs(3), server.accept()).await??;
        let mut bytes = [0; 4096];
        let count = socket.read(&mut bytes).await?;
        let req = std::str::from_utf8(&bytes[..count])?;
        assert_eq!(req.split_whitespace().nth(1), Some(path));
        let reply = format!(
            "HTTP/1.1 {status} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(reply.as_bytes()).await?;
        Ok(req.to_ascii_lowercase())
    }

    #[tokio::test]
    async fn parallel_rejections_rotate_once_and_restart_uses_the_new_grant() -> anyhow::Result<()>
    {
        let server = TcpListener::bind("127.0.0.1:0").await?;
        let origin = format!("http://{}", server.local_addr()?);
        let vault = Vault::test();
        vault
            .write(&Grant::issue(&Reply {
                access_token: "initial".into(),
                refresh_token: "one".into(),
                expires_in: 3600,
            }))
            .await?;
        let auth = Auth::new(&origin, vault.clone())?;
        assert!(auth.restore().await?);
        let client = auth.client()?;
        let jobs = async {
            let a = client.request(Method::GET, "/v1/me")?;
            let b = client.request(Method::GET, "/v1/me")?;
            let (a, b) = tokio::try_join!(client.execute(a), client.execute(b))?;
            assert!(a.status().is_success() && b.status().is_success());
            Ok::<_, anyhow::Error>(())
        };
        let serve = async {
            for _ in 0..2 {
                let read = attempt(&server, "/v1/me", 401, "{}").await?;
                assert!(read.contains("authorization: bearer initial"));
            }
            let form = attempt(
                &server,
                "/auth/oauth2/token",
                200,
                r#"{"access_token":"new","refresh_token":"two","expires_in":3600}"#,
            )
            .await?;
            assert!(form.contains("refresh_token=one"));
            for _ in 0..2 {
                let read = attempt(&server, "/v1/me", 200, "{}").await?;
                assert!(read.contains("authorization: bearer new"));
            }
            Ok::<_, anyhow::Error>(())
        };
        tokio::try_join!(jobs, serve)?;
        let restored = Auth::new(&origin, vault)?;
        assert!(restored.restore().await?);
        assert!(
            restored
                .token(None)
                .await?
                .is_some_and(|value| value == "new")
        );
        assert!(!format!("{client:?}").contains("initial"));
        Ok(())
    }

    #[tokio::test]
    async fn unlocking_retries_persistence_without_rotating_twice() -> anyhow::Result<()> {
        use std::sync::atomic::{AtomicBool, Ordering};
        let locked = Arc::new(AtomicBool::new(true));
        let server = TcpListener::bind("127.0.0.1:0").await?;
        let auth = Auth::new(
            &format!("http://{}", server.local_addr()?),
            Vault::Locked(locked.clone()),
        )?;
        auth.state.lock().await.grant = Some(Grant::issue(&Reply {
            access_token: "initial".into(),
            refresh_token: "one".into(),
            expires_in: 1,
        }));
        let (failure, response) = tokio::join!(
            auth.keep_alive(),
            attempt(
                &server,
                "/auth/oauth2/token",
                200,
                r#"{"access_token":"rotated","refresh_token":"two","expires_in":3600}"#
            )
        );
        response?;
        assert_eq!(failure, Err(Fault::Keyring));
        assert_eq!(auth.restore().await, Err(Fault::Keyring));
        locked.store(false, Ordering::SeqCst);
        assert!(auth.restore().await?);
        assert!(auth.token(None).await?.is_some_and(|v| v == "rotated"));
        assert!(!auth.state.lock().await.unsaved);
        Ok(())
    }

    #[tokio::test]
    async fn minimum_requires_a_newer_client() -> anyhow::Result<()> {
        let server = TcpListener::bind("127.0.0.1:0").await?;
        let auth = Auth::new(&format!("http://{}", server.local_addr()?), Vault::test())?;
        let (min, request) = tokio::join!(
            auth.minimum(),
            attempt(
                &server,
                "/v1/clients/desktop",
                200,
                r#"{"minimumVersion":"1.0.0","feedbackUrl":"https://feedback.example/oauth/_abc"}"#
            )
        );
        assert_eq!(min?.as_deref(), Some("1.0.0"));
        assert_eq!(
            auth.feedback.get().map(String::as_str),
            Some("https://feedback.example/oauth/_abc")
        );
        assert!(!request?.contains("authorization:"));
        Ok(())
    }

    #[tokio::test]
    #[ignore = "bun run test:desktop-auth starts a test API, Mailpit and Chromium"]
    async fn local_browser_handoff() -> anyhow::Result<()> {
        let socket = std::env::var("TONARIS_TEST_SOCKET")?;
        let browser = reqwest::Client::builder()
            // The browser's test socket can close while the UI exercises a large collection.
            .pool_max_idle_per_host(0)
            .unix_socket(std::path::PathBuf::from(socket))
            .build()?;
        let origin = "http://localhost:3101";
        let vault = if std::env::var("TONARIS_TEST_VAULT").as_deref() == Ok("system") {
            Vault::System(format!(
                "temporary-test-{}",
                getrandom::u64().map_err(|_| Fault::Local)?
            ))
        } else {
            Vault::test()
        };
        for agreed in [false, true] {
            let auth = Auth::new(origin, vault.clone())?;
            assert!(!auth.restore().await?);
            assert!(auth.minimum().await?.is_none());
            let login = Login::start(origin).await?;
            browser
                .post("http://localhost/")
                .body(login.url.to_string())
                .send()
                .await?
                .error_for_status()?;
            login.finish(&auth, &CancellationToken::new()).await?;
            let client = auth.client()?;
            let user = auth.account(&client, false).await?;
            assert_eq!(user.admitted, agreed);
            if agreed {
                crate::workspace::tests::live(origin, &client, &user, &browser).await?;
                let peer = Auth::new(origin, Vault::test())?;
                let login = Login::start(origin).await?;
                browser
                    .post("http://localhost/")
                    .body(login.url.to_string())
                    .send()
                    .await?
                    .error_for_status()?;
                login.finish(&peer, &CancellationToken::new()).await?;
                let peer_client = peer.client()?;
                let collaborator = peer.account(&peer_client, false).await?;
                assert!(collaborator.creator);
                crate::workspace::sharing::live(origin, &client, &peer_client, &browser).await?;
                let dir = std::path::PathBuf::from(std::env::var("TONARIS_TEST_SOCKET")?);
                crate::workspace::settings::live(
                    &client,
                    &peer_client,
                    &browser,
                    dir.parent().context("temporary test directory")?,
                )
                .await?;
                peer.sign_out().await?;
            } else {
                assert!(auth.account(&client, true).await?.admitted);
            }
            drop((client, auth));
            let returned = Auth::new(origin, vault.clone())?;
            assert!(returned.restore().await?);
            let current = returned.token(None).await?;
            let refreshed = returned.token(current.clone()).await?;
            assert!(refreshed.is_some() && current != refreshed);
            assert_eq!(
                returned.account(&returned.client()?, false).await?.id,
                user.id
            );
            if agreed {
                let client = returned.client()?;
                let me: tonaris_sync::core::wire::Account =
                    crate::backend::read(&client, "/v1/me").await?;
                let token = crate::deletion::begin(&client, &me.email)
                    .await
                    .map_err(anyhow::Error::msg)?;
                tokio::time::timeout(std::time::Duration::from_secs(20), async {
                    loop {
                        let status = crate::deletion::progress(origin, &token, false).await?;
                        if status != crate::deletion::Status::Deleting {
                            return Ok::<_, anyhow::Error>(status);
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                })
                .await??
                .eq(&crate::deletion::Status::Deleted)
                .then_some(())
                .context("account deletion failed")?;
            }
            returned.sign_out().await?;
            assert!(vault.read().await?.is_none());
        }
        Ok(())
    }
}
