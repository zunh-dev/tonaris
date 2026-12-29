use crate::{
    auth::{Fault, Result},
    sleeves,
};
use std::sync::Arc;
use tokio::sync::watch;
use tonaris_sync::{
    CollectionSnapshot, Sample, Session, Store,
    core::wire::{Mutation, SharedSnapshot},
};

/// The UI observes committed snapshots and sends edits on the worker runtime.
pub trait DesktopBackend {
    fn subscribe(&self) -> watch::Receiver<Arc<CollectionSnapshot>>;
    fn edit(&mut self, items: Vec<Mutation>) -> impl Future<Output = anyhow::Result<()>> + Send;
}

pub enum LiveBackend {
    Connected(Session),
    Offline(Box<Store>),
}
impl DesktopBackend for LiveBackend {
    fn subscribe(&self) -> watch::Receiver<Arc<CollectionSnapshot>> {
        match self {
            Self::Connected(session) => session.subscribe(),
            Self::Offline(store) => store.subscribe(),
        }
    }
    async fn edit(&mut self, items: Vec<Mutation>) -> anyhow::Result<()> {
        match self {
            Self::Connected(session) => session.local(move |s| s.enqueue(&items)).await,
            Self::Offline(store) => store.enqueue(&items),
        }
    }
}

pub struct DemoBackend {
    collection: Sample,
    pub shared: Arc<SharedSnapshot>,
    updates: watch::Sender<Arc<CollectionSnapshot>>,
}

impl DemoBackend {
    pub fn open() -> Result<Self> {
        let collection = Sample::new(sleeves::OWNER, include_bytes!("../assets/owned.json"))
            .map_err(|_| Fault::Local)?;
        let shared = serde_json::from_slice(include_bytes!("../assets/shared.json"))
            .map_err(|_| Fault::Local)?;
        let snapshot = collection.snapshot().map_err(|_| Fault::Local)?;
        let (updates, _) = watch::channel(snapshot);
        let backend = Self {
            collection,
            shared: Arc::new(shared),
            updates,
        };
        if backend
            .shared
            .albums
            .iter()
            .any(|a| a.artwork_url.as_deref().and_then(Self::cover).is_none())
        {
            return Err(Fault::Local);
        }
        Ok(backend)
    }

    pub fn cover(url: &str) -> Option<&'static [u8]> {
        sleeves::cover(url)
    }
}
impl DesktopBackend for DemoBackend {
    fn subscribe(&self) -> watch::Receiver<Arc<CollectionSnapshot>> {
        self.updates.subscribe()
    }
    fn edit(&mut self, items: Vec<Mutation>) -> impl Future<Output = anyhow::Result<()>> + Send {
        std::future::ready(
            self.collection
                .edit(&items)
                .and_then(|()| self.collection.snapshot())
                .map(|copy| {
                    self.updates.send_replace(copy);
                }),
        )
    }
}

impl LiveBackend {
    pub async fn record_undo(&mut self, body: serde_json::Value, done: bool) -> anyhow::Result<()> {
        match self {
            Self::Connected(session) => session.local(move |s| s.record_undo(&body, done)).await,
            Self::Offline(store) => store.record_undo(&body, done),
        }
    }
    pub async fn resolve(&mut self, choice: tonaris_sync::Resolution) -> anyhow::Result<bool> {
        match self {
            Self::Connected(session) => session.local(move |store| store.resolve(choice)).await,
            Self::Offline(store) => store.resolve(choice),
        }
    }
    pub async fn replace_attempt(
        &mut self,
        original: String,
        items: Option<Vec<Mutation>>,
    ) -> anyhow::Result<()> {
        match self {
            Self::Connected(session) => {
                session
                    .local(move |s| s.replace_attempt(&original, items.as_deref()))
                    .await?
            }
            Self::Offline(store) => store.replace_attempt(&original, items.as_deref())?,
        };
        Ok(())
    }
    pub async fn capture_answer(
        &mut self,
        original: String,
        replacement: Mutation,
    ) -> anyhow::Result<()> {
        match self {
            Self::Connected(session) => {
                session
                    .local(move |s| s.answer_capture(&original, &replacement))
                    .await?
            }
            Self::Offline(store) => store.answer_capture(&original, &replacement)?,
        };
        Ok(())
    }
    pub async fn remember(&mut self, device: tonaris_sync::Device) -> anyhow::Result<()> {
        match self {
            Self::Connected(session) => session.local(move |s| s.remember(&device)).await,
            Self::Offline(store) => store.remember(&device),
        }
    }
}

pub async fn read<T: serde::de::DeserializeOwned>(
    api: &tonaris_sync::Client,
    path: &str,
) -> anyhow::Result<T> {
    let request = api
        .request(reqwest::Method::GET, path)?
        .timeout(std::time::Duration::from_secs(10));
    Ok(api
        .execute(request)
        .await?
        .error_for_status()?
        .json()
        .await?)
}

pub async fn inbox(api: &tonaris_sync::Client) -> crate::navigation::Inbox {
    use tonaris_sync::core::wire::{Approvals, Audience, Invitations, Shared};
    let (shared, invites, approvals, sharing) = tokio::join!(
        read::<Shared>(api, "/v1/shared"),
        read::<Invitations>(api, "/v1/invitations"),
        read::<Approvals>(api, "/v1/approvals"),
        read::<Audience>(api, "/v1/sharing"),
    );
    crate::navigation::Inbox {
        shared: shared.ok(),
        sharing: sharing.ok(),
        invitations: invites.map_or(0, |v| v.invitations.len()),
        approvals: approvals.ok(),
    }
}

/// Distinguish an explicit refusal from a lost reply. Callers must reuse
/// the same operation ID when the outcome is uncertain.
#[derive(Debug)]
pub enum ReplyError {
    Refused(String),
    Unconfirmed,
}
pub async fn post<T: serde::de::DeserializeOwned>(
    api: &tonaris_sync::Client,
    path: &str,
    data: &serde_json::Value,
) -> std::result::Result<T, ReplyError> {
    let request = api
        .request(reqwest::Method::POST, path)
        .map_err(|_| ReplyError::Unconfirmed)?
        .timeout(std::time::Duration::from_secs(10))
        .json(data);
    let response = api
        .execute(request)
        .await
        .map_err(|_| ReplyError::Unconfirmed)?;
    if response.status().is_client_error() {
        let status = response.status().as_u16();
        let problem = response
            .json::<serde_json::Value>()
            .await
            .map_err(|_| ReplyError::Unconfirmed)?;
        if matches!(status, 401 | 408 | 429) || problem["code"] == "in_progress" {
            return Err(ReplyError::Unconfirmed);
        }
        let message = problem["detail"]
            .as_str()
            .or_else(|| problem["title"].as_str())
            .ok_or(ReplyError::Unconfirmed)?;
        return Err(ReplyError::Refused(message.to_owned()));
    }
    response
        .error_for_status()
        .map_err(|_| ReplyError::Unconfirmed)?
        .json()
        .await
        .map_err(|_| ReplyError::Unconfirmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context as _;
    use tonaris_sync::core::{
        order,
        wire::{Album, SortDir, SortMode},
    };
    #[tokio::test]
    async fn demo_is_complete_editable_and_ephemeral() -> anyhow::Result<()> {
        let timer = std::time::Instant::now();
        let mut demo = DemoBackend::open()?;
        let mut watch = demo.subscribe();
        let initial = watch.borrow_and_update().clone();
        let albums =
            serde_json::from_value::<Vec<Album>>(serde_json::to_value(&*initial.all("album")?)?)?;
        assert_eq!(albums.len(), 24);
        assert_eq!(initial.all("field")?.len(), 6);
        assert_eq!(initial.unsorted()?.len(), 2);
        assert_eq!(
            initial.all("reference")?[0]["containerId"],
            demo.shared.root_id
        );
        for album in albums.iter().chain(&demo.shared.albums) {
            let data = DemoBackend::cover(album.artwork_url.as_deref().context("missing cover")?)
                .context("missing file")?;
            assert!(data.starts_with(b"RIFF"));
        }
        assert!(timer.elapsed() < std::time::Duration::from_millis(100));
        let mut rows: Vec<_> = albums.iter().collect();
        order::albums(
            &mut rows,
            &SortMode::Year,
            &SortDir::Asc,
            &order::Keys::default(),
        );
        let title = &rows[0].title;
        let item = serde_json::from_value(
            serde_json::json!({"mutationId":"local","name":"album.update","args":{"id":rows[0].id,"title":"Piano sketches"},"base":{"title":title}}),
        )?;
        demo.edit(vec![item]).await?;
        watch.changed().await?;
        assert_eq!(watch.borrow().search("album", "piano sketches", 8)?.0, 1);
        assert_eq!(initial.search("album", "piano sketches", 8)?.0, 0);
        let reopened = DemoBackend::open()?;
        assert_eq!(
            reopened
                .subscribe()
                .borrow()
                .search("album", "piano sketches", 8)?
                .0,
            0
        );
        Ok(())
    }
}
