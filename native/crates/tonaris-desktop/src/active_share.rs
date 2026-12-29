//! The account keeps its own sidebar, view settings and outbox while one
//! authorized share supplies the visible album records and its own edit queue.
use std::sync::Arc;
use tokio::sync::watch;
use tonaris_sync::{
    Access, Client, CollectionSnapshot, Paths, Session, Status, Store, core::wire::Mutation,
};

#[derive(Clone)]
pub struct SharedCopy {
    pub root: String,
    pub copy: Arc<CollectionSnapshot>,
}
impl SharedCopy {
    pub fn readable(&self) -> bool {
        self.copy.status == Status::Live && matches!(self.copy.access, Access::Edit | Access::View)
    }
}
pub fn root(route: &str) -> Option<&str> {
    route
        .strip_prefix("shared/")?
        .split_once('/')
        .map(|(root, _)| root)
}
pub struct Active {
    root: String,
    session: Session,
    changes: watch::Receiver<Arc<CollectionSnapshot>>,
}
impl Active {
    pub async fn open(paths: Paths, api: Client, root: String) -> anyhow::Result<Self> {
        let id = root.clone();
        let store = tokio::task::spawn_blocking(move || Store::open(paths, Some(&id))).await??;
        let session = Session::start(api, store)?;
        let changes = session.subscribe();
        Ok(Self {
            root,
            session,
            changes,
        })
    }
    pub fn current(&mut self) -> SharedCopy {
        SharedCopy {
            root: self.root.clone(),
            copy: self.changes.borrow_and_update().clone(),
        }
    }
    pub async fn next(active: &mut Option<Self>) {
        if let Some(active) = active
            && active.changes.changed().await.is_ok()
        {
            return;
        }
        std::future::pending::<()>().await;
    }
    pub async fn stop(active: &mut Option<Self>) {
        if let Some(a) = active.take() {
            a.session.stop().await;
        }
    }
    pub async fn resolve(
        &self,
        root: &str,
        choice: tonaris_sync::Resolution,
    ) -> anyhow::Result<bool> {
        if root != self.root {
            return Ok(false);
        }
        self.session
            .local(move |store| {
                let current = store.snapshot();
                if current.access == Access::Edit && current.status == Status::Live {
                    store.resolve(choice)
                } else {
                    Ok(false)
                }
            })
            .await
    }
    pub async fn edit(&self, root: &str, items: Vec<Mutation>) -> anyhow::Result<()> {
        self.write(root, crate::startup::Action::Edit(items)).await
    }
    pub async fn write(&self, root: &str, action: crate::startup::Action) -> anyhow::Result<()> {
        use crate::startup::Action;
        if root != self.root {
            return Ok(());
        }
        self.session
            .local(move |store| {
                let current = store.snapshot();
                if current.access == Access::Edit && current.status == Status::Live {
                    match action {
                        Action::Edit(items) => {
                            store.enqueue(&items)?;
                        }
                        Action::CaptureAnswer(old, next) => {
                            store.answer_capture(&old, &next)?;
                        }
                        Action::ReplaceAttempt(old, items) => {
                            store.replace_attempt(&old, items.as_deref())?;
                        }
                        _ => anyhow::bail!("unexpected content action"),
                    }
                }
                Ok(())
            })
            .await
    }
}
