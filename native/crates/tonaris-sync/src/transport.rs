use crate::{
    Access, CollectionSnapshot, Lane, Request, Status, Store, locked, paths::api_origin, stream,
};
use anyhow::{Result, anyhow, ensure};
use futures_util::future::BoxFuture;
use reqwest::{
    Method, RequestBuilder, Response, StatusCode,
    header::{AUTHORIZATION, HeaderValue},
};
use std::{
    fmt,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::watch,
    task::{self, JoinHandle},
    time::sleep,
};
use tokio_util::sync::CancellationToken;
use tonaris_core::wire::{
    BatchResult, KnownOutcome, KnownOutcomeFailed, MutationResult, Outcome, Problem,
};

pub const SILENCE: Duration = Duration::from_secs(45);
const DELAY: Duration = Duration::from_secs(15);
const CAPTURE: Duration = Duration::from_secs(120);

pub fn backoff(attempt: u32) -> Duration {
    let cap = (500u64 << attempt.min(6)).min(30_000);
    Duration::from_millis(getrandom::u64().unwrap_or(cap / 2) % (cap + 1))
}

/// An account-specific token source. A rejection reports the precise token used
/// so callers can share a single refresh even when several requests race.
pub trait Bearer: Send + Sync {
    /// A definitive grant refusal returns None. A temporary failure returns an error.
    fn token(&self, rejected: Option<String>) -> BoxFuture<'_, Result<Option<String>>>;
}

#[derive(Clone)]
pub struct Client {
    bearer: Option<Arc<dyn Bearer>>,
    pub(crate) http: reqwest::Client,
    pub(crate) origin: String,
    token: Arc<Mutex<String>>,
    ended: CancellationToken,
    pub(crate) cache_lock: Arc<Mutex<()>>,
}
impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// # Errors
    /// Rejects invalid origins. Credentials never follow redirects.
    pub fn new(origin: &str, token: String) -> Result<Self> {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(CAPTURE)
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            http,
            bearer: None,
            origin: api_origin(origin)?,
            token: Arc::new(Mutex::new(token)),
            ended: CancellationToken::new(),
            cache_lock: Arc::default(),
        })
    }
    /// Online-only account and access operations never enter either outbox.
    /// Retry an ambiguous reply once using the caller's original ID.
    /// # Errors
    /// Both attempts failed to produce an authoritative answer.
    pub async fn send_now(&self, mutation: tonaris_core::wire::Mutation) -> Result<Outcome> {
        let request = Request::One(Box::new(mutation));
        for _ in 0..2 {
            let job = self
                .request(Method::POST, "/v1/mutations")?
                .json(&request)
                .timeout(Duration::from_secs(10));
            if let Ok(response) = self.execute(job).await {
                let status = response.status().as_u16();
                if let Ok(body) = response.bytes().await
                    && let Ok(mut answers) = decode_answer(&request, status, &body)
                    && let Some(answer) = answers.pop()
                {
                    return Ok(answer.outcome);
                }
            }
        }
        Err(anyhow!("unconfirmed operation"))
    }
    /// Use the same credential source for all streams, snapshots and writes.
    #[must_use]
    pub fn with_bearer(mut self, source: Arc<dyn Bearer>) -> Self {
        self.bearer = Some(source);
        self
    }

    /// # Errors
    /// Send a request built by this client. Only the API may receive credentials.
    /// A replay after refreshing preserves the original body and mutation ID.
    pub async fn execute(&self, request: RequestBuilder) -> Result<Response> {
        ensure!(self.active(), "signed out");
        let mut request = request.build()?;
        ensure!(
            request.url().origin().ascii_serialization() == self.origin
                && request.url().path().starts_with("/v1/"),
            "different API origin"
        );
        let Some(source) = &self.bearer else {
            return Ok(self.http.execute(request).await?);
        };
        let mut rejected = None;
        for _ in 0..2 {
            let Some(token) = source.token(rejected).await? else {
                self.ended.cancel();
                return Err(anyhow!("signed out"));
            };
            let mut auth = HeaderValue::from_str(&format!("Bearer {token}"))?;
            auth.set_sensitive(true);
            request.headers_mut().insert(AUTHORIZATION, auth);
            let retry = request
                .try_clone()
                .ok_or_else(|| anyhow!("body cannot replay"));
            let response = self.http.execute(retry?).await?;
            if response.status() != StatusCode::UNAUTHORIZED {
                return Ok(response);
            }
            rejected = Some(token);
        }
        self.ended.cancel();
        Err(anyhow!("signed out"))
    }

    pub fn active(&self) -> bool {
        !self.ended.is_cancelled()
    }

    fn clear(&self, store: &Store) -> Result<()> {
        self.ended.cancel();
        store.snapshot().invalidate();
        locked(&self.token)?.clear();
        let _guard = locked(&self.cache_lock)?;
        let result = store.paths.clear();
        store.status(Status::SignedOut);
        result
    }

    /// # Errors
    /// Returns an error if the token holder is unavailable.
    pub fn replace_token(&self, token: String) -> Result<()> {
        *locked(&self.token)? = token;
        Ok(())
    }

    /// # Errors
    /// Only relative API paths may carry this account's token.
    /// A signed-out client cannot make further requests.
    pub fn request(&self, method: Method, path: &str) -> Result<RequestBuilder> {
        ensure!(self.active(), "signed out");
        ensure!(path.starts_with("/v1/"), "expected a v1 path");
        let request = self.http.request(method, format!("{}{path}", self.origin));
        if self.bearer.is_some() {
            return Ok(request);
        }
        Ok(request.bearer_auth(locked(&self.token)?.as_str()))
    }
}

#[derive(Debug, Clone)]
pub struct Worker {
    pub api: Client,
    pub store: Arc<Mutex<Store>>,
    pub stop: CancellationToken,
    pub updates: watch::Receiver<Arc<CollectionSnapshot>>,
    pub share: Option<String>,
}
impl Worker {
    pub async fn run<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let store = self.store.clone();
        let stop = self.stop.clone();
        task::spawn_blocking(move || {
            let mut store = locked(&store)?;
            ensure!(!stop.is_cancelled(), "session stopped");
            f(&mut store)
        })
        .await?
    }

    pub async fn status(&self, status: Status) -> Result<()> {
        self.run(move |store| {
            store.status(status);
            Ok(())
        })
        .await
    }

    pub async fn response(&self, response: Response) -> Result<Response> {
        if response.status() == StatusCode::UNAUTHORIZED {
            let api = self.api.clone();
            self.run(move |store| api.clear(store)).await?;
            return Err(anyhow!("signed out"));
        }
        Ok(response)
    }

    async fn send(&self, request: &Request, lane: Lane) -> Result<Vec<MutationResult>> {
        let path = match request {
            Request::One(_) => "/v1/mutations",
            Request::Many(_) => "/v1/batches",
        };
        let job =
            self.api
                .request(Method::POST, path)?
                .json(request)
                .timeout(if lane == Lane::Capture {
                    CAPTURE
                } else {
                    SILENCE
                });
        let response = self.api.execute(job).await?;
        let response = self.response(response).await?;
        let status = response.status();
        let bytes = response.bytes().await?;
        decode_answer(request, status.as_u16(), &bytes)
    }
    async fn delayed(&self, request: Request) -> Result<()> {
        self.run(move |store| store.unconfirmed(&request)).await
    }

    async fn writes(&self, lane: Lane) -> Result<()> {
        let mut updates = self.updates.clone();
        let mut attempt = 0;
        loop {
            // An offline launch must catch up before a retry can leave the device.
            if updates.borrow_and_update().status != Status::Live {
                updates.changed().await?;
                continue;
            }
            let Some(request) = self
                .run(move |store| {
                    if store.snapshot().status == Status::Live {
                        store.next(lane)
                    } else {
                        Ok(None)
                    }
                })
                .await?
            else {
                updates.changed().await?;
                continue;
            };
            if let Ok(results) = self.send(&request, lane).await {
                self.run(move |store| store.answered(&results)).await?;
                attempt = 0;
            } else {
                self.delayed(request).await?;
                sleep(backoff(attempt)).await;
                attempt = attempt.saturating_add(1);
            }
        }
    }

    async fn delays(self) {
        loop {
            tokio::select! {
                ()=self.stop.cancelled()=>return,
                ()=sleep(Duration::from_secs(1))=>{
                    let _=self.run(|store|store.due(crate::outbox::now()?-i64::try_from(DELAY.as_millis())?)).await;
                }
            }
        }
    }

    async fn lane(self, lane: Lane) {
        loop {
            tokio::select! {
                ()=self.stop.cancelled()=>return,
                _=self.writes(lane)=>sleep(Duration::from_secs(1)).await,
            }
        }
    }
}

pub fn decode_answer(request: &Request, status: u16, body: &[u8]) -> Result<Vec<MutationResult>> {
    let ids = request.ids();
    if status == 200 {
        let answers = match request {
            Request::One(_) => vec![serde_json::from_slice::<MutationResult>(body)?],
            Request::Many(batch) => {
                let received: BatchResult = serde_json::from_slice(body)?;
                ensure!(received.batch_id == batch.batch_id, "wrong batch");
                received.items
            }
        };
        ensure!(
            answers.iter().map(|r| r.mutation_id.as_str()).eq(ids),
            "wrong mutation answers"
        );
        return Ok(answers);
    }
    ensure!(
        (400..500).contains(&status) && !matches!(status, 401 | 408 | 429),
        "unconfirmed request"
    );
    let problem: Problem = serde_json::from_slice(body)?;
    ensure!(
        status != 409 || problem.code.as_str() != "in_progress",
        "capture in progress"
    );
    Ok(ids
        .into_iter()
        .map(|id| MutationResult {
            mutation_id: id.into(),
            outcome: Outcome::Known(KnownOutcome::Failed(KnownOutcomeFailed {
                code: problem.code.clone(),
                problem: problem.clone(),
            })),
        })
        .collect())
}

/// One session drives one collection. Dropping its handle stops its stream and both queues.
#[derive(Debug)]
pub struct Session {
    worker: Worker,
    tasks: Vec<JoinHandle<()>>,
}
impl Session {
    /// # Errors
    /// Fails if this store belongs to another server or its shared root is invalid.
    pub fn start(api: Client, store: Store) -> Result<Self> {
        ensure!(store.paths.origin == api.origin, "different API origin");
        ensure!(api.active(), "signed out");
        let share = store.share.clone();
        if let Some(id) = &share {
            ensure!(
                !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
                "bad share ID"
            );
        }
        let worker = Worker {
            api,
            updates: store.subscribe(),
            store: Arc::new(Mutex::new(store)),
            stop: CancellationToken::new(),
            share,
        };
        let mut updates = worker.updates.clone();
        let stop = worker.stop.clone();
        let warm = tokio::spawn(async move {
            loop {
                let current = updates.borrow_and_update().clone();
                if current.seq.is_some() {
                    let _ = task::spawn_blocking(move || current.prepare_search()).await;
                }
                tokio::select! {
                    ()=stop.cancelled()=>return,
                    result=updates.changed()=>if result.is_err(){return;},
                }
            }
        });
        let account = worker.clone();
        let sign_out = tokio::spawn(async move {
            tokio::select! {
                ()=account.stop.cancelled()=>(),
                ()=account.api.ended.cancelled()=>{
                    let api=account.api.clone();
                    let _=account.run(move |store|api.clear(store)).await;
                    account.stop.cancel();
                }
            }
        });
        let tasks = vec![
            sign_out,
            warm,
            tokio::spawn(worker.clone().delays()),
            tokio::spawn(stream::follow(worker.clone())),
            tokio::spawn(worker.clone().lane(Lane::Main)),
            tokio::spawn(worker.clone().lane(Lane::Capture)),
        ];
        Ok(Self { worker, tasks })
    }

    pub fn subscribe(&self) -> watch::Receiver<Arc<CollectionSnapshot>> {
        self.worker.updates.clone()
    }
    pub fn snapshot(&self) -> Arc<CollectionSnapshot> {
        self.worker.updates.borrow().clone()
    }

    /// Perform a local transaction on the blocking pool.
    /// # Errors
    /// Propagates storage errors or cancellation.
    pub async fn local<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.worker.run(action).await
    }

    /// # Errors
    /// Stops waiting if the account signs out or loses access to this share.
    pub async fn await_seq(&self, seq: u64) -> Result<()> {
        let mut updates = self.subscribe();
        loop {
            {
                let snapshot = updates.borrow_and_update();
                ensure!(
                    snapshot.status != Status::SignedOut
                        && !matches!(snapshot.access, Access::Lost | Access::View),
                    "access ended"
                );
                if snapshot.seq.is_some_and(|s| s >= seq) {
                    return Ok(());
                }
            }
            tokio::select! {
                ()=self.worker.stop.cancelled()=>return Err(anyhow!("stopped")),
                result=updates.changed()=>result?,
            }
        }
    }

    async fn finish(&mut self) {
        self.worker.stop.cancel();
        for job in self.tasks.drain(..) {
            let _ = job.await;
        }
    }
    pub async fn stop(mut self) {
        self.finish().await;
    }
    /// Stop related share sessions first, then discard the entire account copy.
    /// # Errors
    /// Propagates local cleanup failures.
    pub async fn sign_out(mut self) -> Result<()> {
        self.finish().await;
        let store = self.worker.store.clone();
        let api = self.worker.api.clone();
        task::spawn_blocking(move || {
            let store = locked(&store)?;
            api.clear(&store)
        })
        .await?
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.worker.stop.cancel();
        self.snapshot().invalidate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Paths, Stage};
    use serde_json::{Value, json};

    #[test]
    fn unanswered_and_waiting_writes_are_distinct() -> Result<()> {
        let trace: Value = serde_json::from_str(include_str!(
            "../../../../packages/domain/fixtures/sync.json"
        ))?;
        let dir = tempfile::tempdir()?;
        let mut store = Store::open(
            Paths::at(dir.path(), dir.path(), "https://test.invalid", "user")?,
            None,
        )?;
        store.bootstrap(trace["snapshots"][0].to_string().as_bytes())?;
        let mutation = &trace["writes"][0]["mutation"];
        store.enqueue(&[serde_json::from_value(mutation.clone())?])?;
        store.due(i64::MAX)?;
        assert_eq!(store.snapshot().saves()?[0].stage, Stage::Pending);
        assert!(store.next(Lane::Main)?.is_some());
        store.due(0)?;
        assert_eq!(store.snapshot().saves()?[0].stage, Stage::Pending);
        store.due(i64::MAX)?;
        assert_eq!(store.snapshot().saves()?[0].stage, Stage::Unconfirmed);
        let request = store
            .next(Lane::Main)?
            .ok_or_else(|| anyhow!("no request"))?;
        let error = json!({"status":409,"code":"in_progress","type":"about:blank","title":"Later"})
            .to_string();
        for status in [408, 409, 429, 500, 502, 503] {
            assert!(decode_answer(&request, status, error.as_bytes()).is_err());
        }
        let reply = json!({"mutationId":mutation["mutationId"],"outcome":{"status":"confirmed","seq":7,"result":{}}});
        store.answered(&decode_answer(&request, 200, reply.to_string().as_bytes())?)?;
        store.due(i64::MAX)?;
        assert_eq!(store.snapshot().saves()?[0].stage, Stage::Unconfirmed);
        assert!(store.next(Lane::Main)?.is_none());
        store.apply(&serde_json::from_value::<Vec<_>>(
            trace["streams"][0]["changes"].clone(),
        )?)?;
        assert_eq!(store.snapshot().saves()?[0].stage, Stage::Confirmed);
        for n in 0..100 {
            assert!(backoff(n) <= Duration::from_secs(30));
            assert!(backoff(0) <= Duration::from_millis(500));
        }
        Ok(())
    }
}
