use crate::{
    Access, CollectionSnapshot, Device, Paths, Status, bootstrap, outbox, paths::private_directory,
    snapshot::Dirty,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value;
use std::{
    collections::HashSet,
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::sync::watch;
use tonaris_core::{
    ids::Ids,
    wire::{Change, CommandShareInviteArgsRole, Entity, SharedSnapshot},
};

#[derive(Debug)]
pub struct Store {
    pub(crate) db: Connection,
    pub(crate) paths: Paths,
    pub(crate) share: Option<String>,
    pub(crate) ids: Ids,
    access: Access,
    epoch: Arc<AtomicU64>,
    updates: watch::Sender<Arc<CollectionSnapshot>>,
}

pub fn text<'v>(value: &'v Value, key: &str) -> Result<&'v str> {
    value[key]
        .as_str()
        .with_context(|| format!("missing {key}"))
}

pub fn identity(kind: &str, v: &Value, account: &str) -> Result<String> {
    let pair = |a, b| -> Result<String> { Ok(format!("{}:{}", text(v, a)?, text(v, b)?)) };
    match kind {
        "membership" => pair("listId", "albumId"),
        "fieldValue" => pair("albumId", "fieldId"),
        "position" => pair("viewKey", "itemId"),
        "link" => pair("albumId", "service"),
        "view" => Ok(text(v, "viewKey")?.into()),
        "defaults" => Ok(account.into()),
        "reference" => Ok(text(v, "containerId")?.into()),
        _ => Ok(text(v, "id")?.into()),
    }
}

fn keys<'a>(kind: &str, v: &'a Value) -> (&'a str, &'a str) {
    let key = |key: &str| v[key].as_str().unwrap_or_default();
    match kind {
        "membership" => (key("listId"), key("albumId")),
        "fieldValue" => (key("albumId"), key("fieldId")),
        "link" => (key("albumId"), key("service")),
        "container" => (key("parentId"), ""),
        "position" => (key("viewKey"), key("itemId")),
        _ => ("", ""),
    }
}

pub fn insert(db: &Connection, kind: &str, v: &Value, account: &str) -> Result<()> {
    let id = identity(kind, v, account)?;
    let (a, b) = keys(kind, v);
    db.prepare_cached("INSERT INTO records(kind,id,body,owner,target) VALUES (?,?,?,?,?)")?
        .execute(params![kind, id, serde_json::to_string(v)?, a, b])?;
    Ok(())
}

pub fn value(db: &Connection, kind: &str, id: &str) -> Result<Value> {
    let raw: Option<String> = db
        .prepare_cached("SELECT visible FROM records WHERE kind=? AND id=?")?
        .query_row([kind, id], |row| row.get(0))
        .optional()?;
    Ok(serde_json::from_str(raw.as_deref().unwrap_or("null"))?)
}

pub fn put(
    db: &Connection,
    dirty: &mut Dirty,
    kind: &str,
    id: &str,
    body: &Value,
    local: bool,
) -> Result<()> {
    let before = value(db, kind, id)?;
    let (old_a, old_b) = keys(kind, &before);
    dirty.touch(kind, id, old_a, old_b);
    let (a, b) = keys(kind, body);
    dirty.touch(kind, id, a, b);
    let raw = serde_json::to_string(body)?;
    if local {
        db.prepare_cached("INSERT INTO records(kind,id,overlay,owner,target) VALUES (?,?,?,?,?)
            ON CONFLICT(kind,id) DO UPDATE SET overlay=excluded.overlay,owner=excluded.owner,target=excluded.target")?
            .execute(params![kind,id,raw,a,b])?;
    } else if body.is_null() {
        db.prepare_cached("DELETE FROM records WHERE kind=? AND id=?")?
            .execute([kind, id])?;
    } else {
        db.prepare_cached("INSERT INTO records(kind,id,body,owner,target) VALUES (?,?,?,?,?)
            ON CONFLICT(kind,id) DO UPDATE SET body=excluded.body,overlay=NULL,owner=excluded.owner,target=excluded.target")?
            .execute(params![kind,id,raw,a,b])?;
    }
    Ok(())
}

pub fn cursor(db: &Connection) -> Result<Option<u64>> {
    let seq: Option<i64> = db.query_row("SELECT seq FROM meta", [], |row| row.get(0))?;
    Ok(seq.map(u64::try_from).transpose()?)
}

impl Store {
    /// # Errors
    /// Fails if this account's private copy cannot be opened, migrated or read.
    pub fn open(paths: Paths, share: Option<&str>) -> Result<Self> {
        private_directory(&paths.data)?;
        let path = paths.database(share);
        let mut db = Connection::open(&path)?;
        db.execute_batch(include_str!("schema.sql"))?;
        let tx = db.transaction()?;
        let version: i64 = tx.query_row("SELECT version FROM meta", [], |row| row.get(0))?;
        ensure!(version <= 1, "copy requires a newer client");
        if version < 1 || share.is_some() {
            tx.execute_batch("DELETE FROM records; UPDATE meta SET seq=NULL,version=1;")?;
        }
        tx.execute(
            "UPDATE saves SET stage='unconfirmed' WHERE stage='pending' AND sent IS NOT NULL",
            [],
        )?;
        tx.commit()?;
        let access = if share.is_some() {
            Access::Checking
        } else {
            Access::Owned
        };
        let epoch = Arc::new(AtomicU64::default());
        let first = CollectionSnapshot::pin(
            &path,
            access,
            &epoch,
            None,
            &Dirty::default(),
            HashSet::new(),
        )?;
        let (updates, _) = watch::channel(Arc::new(first));
        Ok(Self {
            db,
            paths,
            share: share.map(str::to_owned),
            ids: Ids::default(),
            access,
            epoch,
            updates,
        })
    }

    pub fn snapshot(&self) -> Arc<CollectionSnapshot> {
        self.updates.borrow().clone()
    }
    pub fn subscribe(&self) -> watch::Receiver<Arc<CollectionSnapshot>> {
        self.updates.subscribe()
    }
    pub(crate) fn status(&self, status: Status) {
        if status == Status::SignedOut {
            self.epoch.fetch_add(1, Ordering::AcqRel);
        }
        let completed: Option<i64> = if status == Status::Live {
            self.db
                .query_row(
                    "INSERT OR REPLACE INTO last_sync VALUES(1,unixepoch()) RETURNING finished",
                    [],
                    |r| r.get(0),
                )
                .ok()
        } else {
            None
        };
        self.updates.send_modify(|current| {
            let next = Arc::make_mut(current);
            next.status = status;
            if completed.is_some() {
                next.last_sync = completed;
            }
        });
    }
    pub(crate) fn writable(&self) -> bool {
        matches!(self.access, Access::Owned | Access::Edit)
            && self.snapshot().status != Status::SignedOut
    }

    pub(crate) fn publish(&self, dirty: &Dirty, elsewhere: HashSet<String>) -> Result<()> {
        let path = self.paths.database(self.share.as_deref());
        let next = CollectionSnapshot::pin(
            &path,
            self.access,
            &self.epoch,
            Some(&self.snapshot()),
            dirty,
            elsewhere,
        )?;
        self.updates.send_replace(Arc::new(next));
        Ok(())
    }

    /// # Errors
    /// Returns storage errors. Device settings never travel with a mutation.
    pub fn remember(&self, device: &Device) -> Result<()> {
        self.db
            .execute("UPDATE meta SET device=?", [serde_json::to_string(device)?])?;
        self.publish(&Dirty::default(), HashSet::new())
    }

    /// Persist the exact request before sending it. Only a terminal answer
    /// for the same request may clear it, including after a restart.
    /// # Errors
    /// Rejects different in-flight requests and non-owner stores.
    pub fn record_undo(&self, body: &Value, finished: bool) -> Result<()> {
        ensure!(
            self.share.is_none() && body["mutationId"].is_string(),
            "invalid undo"
        );
        let raw = serde_json::to_string(body)?;
        let changed = if finished {
            self.db
                .execute("DELETE FROM drafts WHERE id='history' AND input=?", [raw])?
        } else {
            self.db.execute(
                "INSERT INTO drafts(id,name,input) VALUES('history','history.undo',?)
                ON CONFLICT(id) DO UPDATE SET input=excluded.input WHERE input=excluded.input",
                [raw],
            )?
        };
        ensure!(changed == 1, "another undo is pending");
        self.publish(&Dirty::default(), HashSet::new())
    }

    fn replace(
        &mut self,
        access: Access,
        load: impl FnOnce(&Transaction<'_>) -> Result<u64>,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM conflict_values", [])?;
        tx.execute("DELETE FROM records", [])?;
        let seq = load(&tx)?;
        tx.execute("UPDATE meta SET seq=?", [i64::try_from(seq)?])?;
        let mut dirty = Dirty {
            all: true,
            ..Dirty::default()
        };
        if self.share.is_some() {
            crate::drafts::recheck(&tx, access == Access::Edit)?;
        }
        if matches!(access, Access::Owned | Access::Edit) {
            outbox::settle(&tx, &mut dirty, &self.paths.account, seq)?;
        }
        tx.commit()?;
        if self.share.is_some() {
            self.epoch.fetch_add(1, Ordering::AcqRel);
        }
        self.access = access;
        self.publish(&dirty, HashSet::new())
    }

    /// # Errors
    /// Any parse, read or write failure rolls back the replacement.
    pub fn bootstrap(&mut self, reader: impl Read) -> Result<()> {
        ensure!(self.share.is_none(), "expected a shared snapshot");
        let account = self.paths.account.clone();
        self.replace(Access::Owned, |tx| bootstrap::ingest(tx, &account, reader))
    }

    /// # Errors
    /// Rejects snapshots belonging to a different share.
    pub fn shared(&mut self, snapshot: &SharedSnapshot) -> Result<()> {
        ensure!(
            self.share.as_deref() == Some(&snapshot.root_id),
            "wrong root"
        );
        let access = if snapshot.role == CommandShareInviteArgsRole::Edit {
            Access::Edit
        } else {
            Access::View
        };
        self.replace(access, |tx| {
            let v = serde_json::to_value(snapshot)?;
            for (key, kind) in bootstrap::GROUPS {
                if let Some(rows) = v[*key].as_array() {
                    for row in rows {
                        insert(tx, kind, row, "")?;
                    }
                }
            }
            Ok(snapshot.seq)
        })
    }

    /// # Errors
    /// Preserves the outbox on reset or disconnection. Revoked shares lose their local copy.
    pub fn reset(&mut self, revoked: bool) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch("DELETE FROM records; UPDATE meta SET seq=NULL;")?;
        if self.share.is_some() && revoked {
            crate::drafts::recheck(&tx, false)?;
        }
        tx.commit()?;
        if self.share.is_some() {
            self.access = if revoked {
                Access::Lost
            } else {
                Access::Checking
            };
        }
        self.epoch.fetch_add(1, Ordering::AcqRel);
        self.publish(
            &Dirty {
                all: true,
                ..Dirty::default()
            },
            HashSet::new(),
        )
    }

    /// # Errors
    /// Rejects a gap without advancing any part of the transaction.
    pub fn apply(&mut self, changes: &[Change]) -> Result<()> {
        ensure!(
            self.share.is_none(),
            "a share advances only after a fresh read"
        );
        let tx = self.db.transaction()?;
        let mut seq = cursor(&tx)?.context("missing bootstrap")?;
        let mut dirty = Dirty::default();
        let mut elsewhere = HashSet::new();
        for change in changes {
            if change.seq <= seq {
                continue;
            }
            ensure!(seq.checked_add(1) == Some(change.seq), "change gap");
            seq = change.seq;
            let Entity::Known(row) = &change.entity else {
                continue;
            };
            let record = serde_json::to_value(row)?;
            let kind = text(&record, "entity")?;
            let body = &record["data"];
            ensure!(
                body.is_null() == (change.op.as_str() == "delete")
                    && (body.is_null() || identity(kind, body, &self.paths.account)? == change.id),
                "inconsistent stream record"
            );
            tx.prepare_cached("DELETE FROM conflict_values WHERE kind=? AND record=?")?
                .execute([kind, &change.id])?;
            put(&tx, &mut dirty, kind, &change.id, body, false)?;
            let local = if let Some(id) = &change.mutation_id {
                tx.prepare_cached("SELECT 1 FROM saves WHERE id=?")?
                    .exists([id])?
            } else {
                false
            };
            if !local {
                elsewhere.insert(change.id.clone());
            }
        }
        tx.execute("UPDATE meta SET seq=?", [i64::try_from(seq)?])?;
        outbox::settle(&tx, &mut dirty, &self.paths.account, seq)?;
        tx.commit()?;
        self.publish(&dirty, elsewhere)
    }
}
