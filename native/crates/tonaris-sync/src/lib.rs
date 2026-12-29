//! Local-first collection engine for the native Tonaris clients (TS-20–28).
pub(crate) mod artwork;
pub(crate) mod bootstrap;
pub(crate) mod drafts;
pub(crate) mod edits;
pub(crate) mod outbox;
pub(crate) mod paths;
pub(crate) mod sample;
pub(crate) mod snapshot;
pub(crate) mod store;
pub(crate) mod stream;
pub(crate) mod transport;

pub use artwork::Artwork;
pub use drafts::Draft;
pub use edits::Retry as Comparison;
pub use outbox::{Lane, Report, Request, Resubmitted, Save, Stage};
pub use outbox::{Resolution, can_retry};
pub use paths::{Paths, api_origin};
pub use sample::Sample;
pub use snapshot::{Access, CollectionSnapshot, Device, Status};
pub use store::Store;
pub use tonaris_core as core;
pub use transport::{Bearer, Client, Session};

use anyhow::{Result, anyhow};
use std::sync::{Mutex, MutexGuard};

fn locked<T>(value: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    value.lock().map_err(|_| anyhow!("sync state unavailable"))
}
