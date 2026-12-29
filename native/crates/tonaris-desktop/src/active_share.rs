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

    pub async fn write(
        active: Option<&Self>,
        root: &str,
        action: Action,
    ) -> anyhow::Result<Option<Vec<String>>> {
        let Some(a) = active.filter(|a| a.root == root) else {
            return Ok(Some(unsent(&action)));
        };
        a.session
            .local(move |store| {
                let current = store.snapshot();
                if current.access != Access::Edit || current.status != Status::Live {
                    return Ok(Some(unsent(&action)));
                }
                match action {
                    Action::Edit(items) => store.enqueue(&items)?,
                    Action::CaptureAnswer(old, next) => {
                        store.answer_capture(&old, &next)?;
                    }
                    Action::ReplaceAttempt(old, items) => {
                        store.replace_attempt(&old, items.as_deref())?;
                    }
                    _ => anyhow::bail!("unexpected content action"),
                }
                Ok(None)
            })
            .await
    }
    fn busy(&self) -> bool {
        let copy = self.session.snapshot();
        copy.access == Access::Edit
            && copy.saves().is_ok_and(|saves| {
                saves.iter().any(|s| {
                    matches!(
                        s.stage,
                        Stage::Pending | Stage::Unconfirmed | Stage::Waiting
                    )
                })
            })
    }
}
use crate::startup::Action;
use std::time::{Duration, Instant};
use tonaris_sync::Stage;

fn unsent(action: &Action) -> Vec<String> {
    let items: &[Mutation] = match action {
        Action::Edit(items) | Action::ReplaceAttempt(_, Some(items)) => items,
        Action::CaptureAnswer(_, item) => std::slice::from_ref(item),
        _ => return vec![],
    };
    items
        .iter()
        .filter_map(|m| tonaris_sync::Draft::from_mutation(m).map(|d| d.input.to_string()))
        .collect()
}

// Keep a departing editor's writer alive while outstanding requests settle.
// No view receives this snapshot. Returning reuses the same SQLite writer.
#[derive(Default)]
pub struct Drains(std::collections::HashMap<String, (Instant, Active)>);
impl Drains {
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub async fn clear(&mut self) {
        for (_, (_, a)) in self.0.drain() {
            a.session.stop().await;
        }
    }
    pub async fn put(&mut self, current: &mut Option<Active>) {
        if let Some(a) = current.take() {
            if a.busy() {
                self.0.insert(a.root.clone(), (Instant::now(), a));
            } else {
                a.session.stop().await;
            }
        }
    }
    pub async fn open(&mut self, paths: Paths, api: Client, root: String) -> Option<Active> {
        if let Some((_, a)) = self.0.remove(&root) {
            return Some(a);
        }
        Active::open(paths, api, root).await.ok()
    }
    pub async fn sweep(&mut self) {
        let finished = self
            .0
            .iter()
            .filter(|(_, (t, a))| t.elapsed() > Duration::from_secs(30) || !a.busy())
            .map(|(root, _)| root.clone())
            .collect::<Vec<_>>();
        for root in finished {
            if let Some((_, a)) = self.0.remove(&root) {
                a.session.stop().await;
            }
        }
    }
}
