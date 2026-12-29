//! A small, isolated collection for the interactive demo. All pages, including
//! those held by old snapshots, belong to private in-memory databases.
use crate::store::{put, text, value};
use crate::{Access, CollectionSnapshot, bootstrap, edits, outbox, snapshot::Dirty};
use anyhow::{Result, ensure};
use rusqlite::{
    Connection,
    backup::{Backup, StepResult},
};
use serde_json::{Value, json};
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
        db.execute_batch(
            "PRAGMA temp_store=MEMORY;
            CREATE TABLE recycled(unit TEXT,kind TEXT,id TEXT,body TEXT)",
        )?;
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
            let args = &envelope["args"];
            if name == "trash.recover" {
                restore(&tx, &mut dirty, args)?;
                continue;
            }
            if name == "trash.purge" {
                if let Some(keys) = args["unitIds"].as_array() {
                    for key in keys.iter().filter_map(Value::as_str) {
                        forget(&tx, &mut dirty, key)?;
                    }
                }
                continue;
            }
            ensure!(
                edits::projectable(name),
                "This action needs a live account."
            );
            edits::project(&tx, &mut dirty, &self.account, &envelope, outbox::now()?)?;
            if name == "field.delete" {
                tx.execute("DELETE FROM recycled WHERE kind='fieldValue' AND json_extract(body,'$.fieldId')=?", [text(args,"id")?])?;
            } else if name == "field.removeOption" {
                let field = text(args, "fieldId")?;
                let option = text(args, "optionId")?;
                let mut query=tx.prepare("SELECT id,body FROM recycled WHERE kind='fieldValue' AND json_extract(body,'$.fieldId')=?")?;
                let rows = query
                    .query_map([field], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                for (id, body) in rows {
                    let mut row: Value = serde_json::from_str(&body)?;
                    if tonaris_core::fields::deselect(&mut row["value"], option) {
                        tx.execute(
                            "UPDATE recycled SET body=? WHERE kind='fieldValue' AND id=?",
                            [row.to_string(), id],
                        )?;
                    }
                }
            }
            if matches!(name, "album.delete" | "container.delete") {
                recycle(&tx, &mut dirty, args, name == "album.delete")?;
            }
            tx.execute_batch("DELETE FROM records WHERE overlay='null';UPDATE records SET body=overlay,overlay=NULL WHERE overlay IS NOT NULL;")?;
        }
        tx.execute_batch("UPDATE meta SET seq=seq+1;")?;
        tx.commit()?;
        Ok(())
    }
}

// Only demo sessions keep the deleted projections in memory. A real collection
// never downloads a hidden record to reconstruct the contents of Trash.
fn recycle(db: &Connection, dirty: &mut Dirty, args: &Value, album: bool) -> Result<()> {
    use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
    let unit = text(args, "unitId")?;
    let root = text(args, "id")?;
    let kind = if album { "album" } else { "container" };
    db.execute("INSERT INTO recycled SELECT ?,kind,id,body FROM records WHERE overlay='null' AND body IS NOT NULL",[unit])?;
    let mut statement = db.prepare("SELECT id,body FROM recycled WHERE unit=? AND kind=?")?;
    let mut rows = statement.query([unit, kind])?;
    let mut members = vec![];
    let mut primary = Value::Null;
    while let Some(row) = rows.next()? {
        let record: Value = serde_json::from_slice(row.get_ref(1)?.as_bytes()?)?;
        if row.get_ref(0)?.as_str()? == root {
            primary = record;
        } else {
            members.push(record);
        }
    }
    if primary.is_null() {
        return Ok(());
    }
    let folders = members.iter().filter(|r| r["kind"] == "folder").count();
    let now = OffsetDateTime::now_utc();
    let until = now + Duration::days(i64::try_from(tonaris_core::tables::TRASH_RETENTION_DAYS)?);
    let summary = json!({"id":unit,"rootId":root,"kind":if album{json!("album")}else{primary["kind"].clone()},
        "name":primary[if album{"title"}else{"name"}],"artist":primary["artistCredit"],"parentId":primary["parentId"],
        "deletedAt":now.format(&Rfc3339)?,"expiresAt":until.format(&Rfc3339)?,
        "members":members,"folders":folders,"lists":members.len()-folders});
    put(db, dirty, "trashUnit", unit, &summary, false)
}
fn restore(db: &Connection, dirty: &mut Dirty, args: &Value) -> Result<()> {
    let unit = text(args, "unitId")?;
    let summary = value(db, "trashUnit", unit)?;
    if summary.is_null() {
        return Ok(());
    }
    let mut stmt =
        db.prepare("SELECT kind,id,body FROM recycled WHERE unit=? ORDER BY kind='membership'")?;
    let mut rows = stmt.query([unit])?;
    let mut deferred = vec![];
    while let Some(row) = rows.next()? {
        let kind = row.get_ref(0)?.as_str()?;
        let key = row.get_ref(1)?.as_str()?;
        let mut item: Value = serde_json::from_slice(row.get_ref(2)?.as_bytes()?)?;
        if kind == "container" && summary["rootId"] == key {
            for field in ["name", "parentId"] {
                if let Some(v) = args.get(field) {
                    item[field] = v.clone();
                }
            }
        }
        if kind == "membership"
            && (value(db, "container", text(&item, "listId")?)?.is_null()
                || value(db, "album", text(&item, "albumId")?)?.is_null())
        {
            // Transfer the entry to the unit that is still in Trash, so either
            // restore order can reunite an album with its list.
            let mut query=db.prepare("SELECT unit FROM recycled WHERE (kind='container' AND id=?) OR (kind='album' AND id=?)")?;
            let other = query
                .query_map([text(&item, "listId")?, text(&item, "albumId")?], |r| {
                    r.get::<_, String>(0)
                })?;
            for target in other {
                let target = target?;
                if target != unit {
                    deferred.push((key.to_owned(), target));
                    break;
                }
            }
            continue;
        }
        put(db, dirty, kind, key, &item, false)?;
    }
    for (key, other) in deferred {
        db.execute(
            "UPDATE recycled SET unit=? WHERE id=? AND kind='membership' AND unit=?",
            [other.as_str(), key.as_str(), unit],
        )?;
    }
    forget(db, dirty, unit)
}
fn forget(db: &Connection, dirty: &mut Dirty, unit: &str) -> Result<()> {
    db.execute("DELETE FROM recycled WHERE unit=?", [unit])?;
    put(db, dirty, "trashUnit", unit, &Value::Null, false)
}
