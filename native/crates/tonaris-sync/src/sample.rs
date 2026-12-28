//! A small, isolated collection for the interactive demo. All pages, including
//! those held by old snapshots, belong to private in-memory databases.
use crate::{Access, CollectionSnapshot, bootstrap, edits, outbox, snapshot::Dirty};
use anyhow::{Result, ensure};
use rusqlite::{
    Connection,
    backup::{Backup, StepResult},
};
use std::{
    collections::HashSet,
    sync::{Arc, atomic::AtomicU64},
};
use tonaris_core::wire::Mutation;

#[derive(Debug)]
pub struct Sample {
    db: Connection,
    account: String,
}
impl Sample {
    /// # Errors
    /// Fails if the bundled collection is not a valid bootstrap.
    pub fn new(account: &str, bytes: &[u8]) -> Result<Self> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA temp_store=MEMORY")?;
        db.execute_batch(include_str!("schema.sql"))?;
        let tx = db.transaction()?;
        let seq = bootstrap::ingest(&tx, account, bytes)?;
        tx.execute("UPDATE meta SET seq=?", [i64::try_from(seq)?])?;
        tx.commit()?;
        Ok(Self {
            db,
            account: account.to_owned(),
        })
    }
    /// # Errors
    /// Fails if SQLite could not copy the in-memory pages.
    pub fn snapshot(&self) -> Result<Arc<CollectionSnapshot>> {
        let mut copy = Connection::open_in_memory()?;
        {
            let backup = Backup::new(&self.db, &mut copy)?;
            ensure!(
                backup.step(-1)? == StepResult::Done,
                "demo copy unavailable"
            );
        }
        let snapshot = CollectionSnapshot::from_db(
            copy,
            Access::Owned,
            &Arc::new(AtomicU64::default()),
            None,
            &Dirty::default(),
            HashSet::new(),
        )?;
        Ok(Arc::new(snapshot))
    }
    /// # Errors
    /// Fails atomically if a command requires a network service or cannot be projected.
    pub fn edit(&mut self, mutations: &[Mutation]) -> Result<()> {
        let tx = self.db.transaction()?;
        let mut dirty = Dirty {
            all: true,
            ..Dirty::default()
        };
        for mutation in mutations {
            let envelope = serde_json::to_value(mutation)?;
            let name = crate::store::text(&envelope, "name")?;
            ensure!(
                !edits::online(name)
                    && !name.starts_with("trash.")
                    && !matches!(name, "album.capture" | "album.import"),
                "This action needs a live account."
            );
            edits::project(&tx, &mut dirty, &self.account, &envelope, outbox::now()?)?;
        }
        tx.execute_batch("DELETE FROM records WHERE overlay='null';UPDATE records SET body=overlay,overlay=NULL WHERE overlay IS NOT NULL;UPDATE meta SET seq=seq+1;")?;
        tx.commit()?;
        Ok(())
    }
}
