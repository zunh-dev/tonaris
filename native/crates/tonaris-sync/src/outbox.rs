use crate::{
    Store,
    edits::{self, Creators, Retry},
    snapshot::Dirty,
    store::{cursor, put},
};
use anyhow::{Result, anyhow, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, HashSet};
use tonaris_core::{
    ids::Ids,
    tables::MAX_BATCH_ITEMS,
    wire::{Batch, BatchItem, Command, KnownOutcome, Mutation, MutationResult, Outcome},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Main,
    Capture,
}
impl Lane {
    const fn key(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Capture => "capture",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Pending,
    Unconfirmed,
    Waiting,
    Confirmed,
    Conflict,
    Failed,
    Skipped,
    NeedsInput,
    NeedsApproval,
}
impl Stage {
    fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "pending" => Self::Pending,
            "unconfirmed" | "delayed" => Self::Unconfirmed,
            "waiting" => Self::Waiting,
            "confirmed" => Self::Confirmed,
            "failed" => Self::Failed,
            "conflict" => Self::Conflict,
            "skipped" => Self::Skipped,
            "needs_input" => Self::NeedsInput,
            "needs_approval" => Self::NeedsApproval,
            _ => return Err(anyhow!("unknown save state")),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Save {
    pub mutation: Mutation,
    pub batch: String,
    pub stage: Stage,
    pub outcome: Option<Outcome>,
}
#[derive(Debug, Clone)]
pub struct Report {
    pub batch: String,
    pub items: Vec<Save>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resubmitted {
    Gone,
    Unchanged,
    Sent(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Request {
    One(Box<Mutation>),
    Many(Batch),
}
impl Request {
    pub(crate) fn ids(&self) -> Vec<&str> {
        match self {
            Self::One(m) => vec![&m.mutation_id],
            Self::Many(b) => b
                .items
                .iter()
                .map(|i| i.mutation.mutation_id.as_str())
                .collect(),
        }
    }
}

fn read(db: &Connection, filter: &str) -> Result<Vec<Save>> {
    let mut statement = db.prepare(&format!(
        "SELECT envelope,report,stage,answer FROM saves WHERE {filter} ORDER BY report,place"
    ))?;
    let mut rows = statement.query([])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let answer: Option<String> = row.get(3)?;
        items.push(Save {
            mutation: serde_json::from_slice(row.get_ref(0)?.as_bytes()?)?,
            batch: row.get(1)?,
            stage: Stage::parse(row.get_ref(2)?.as_str()?)?,
            outcome: answer.map(|s| serde_json::from_str(&s)).transpose()?,
        });
    }
    Ok(items)
}
pub fn saves(db: &Connection) -> Result<Vec<Save>> {
    read(db, "dismissed=0")
}
pub fn reports(db: &Connection) -> Result<Vec<Report>> {
    let mut batches = BTreeMap::<String, Vec<Save>>::new();
    for save in saves(db)? {
        batches.entry(save.batch.clone()).or_default().push(save);
    }
    Ok(batches
        .into_iter()
        .filter(|(_, items)| {
            items.len() > 1 && items.iter().any(|item| item.stage != Stage::Confirmed)
        })
        .map(|(batch, items)| Report { batch, items })
        .collect())
}

/// Rebuild just the overlaid rows against their latest server values, in durable order.
/// Dropping an earlier optimistic edit never drops another edit to the same album.
fn rebase(db: &Connection, dirty: &mut Dirty, account: &str) -> Result<()> {
    let before: Vec<(String, String, Option<String>)> = db
        .prepare("SELECT kind,id,body FROM records WHERE overlay IS NOT NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (kind, id, body) in before {
        put(
            db,
            dirty,
            &kind,
            &id,
            &serde_json::from_str(body.as_deref().unwrap_or("null"))?,
            false,
        )?;
    }
    let mut stmt=db.prepare("SELECT stamp,envelope FROM saves WHERE stage IN ('pending','unconfirmed','waiting','delayed') ORDER BY clock")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        edits::project(
            db,
            dirty,
            account,
            &serde_json::from_slice(row.get_ref(1)?.as_bytes()?)?,
            row.get(0)?,
        )?;
    }
    Ok(())
}

pub fn settle(db: &Connection, dirty: &mut Dirty, account: &str, seq: u64) -> Result<()> {
    db.execute(
        "UPDATE saves SET stage='confirmed' WHERE stage IN ('waiting','delayed') AND wait_for<=?",
        [i64::try_from(seq)?],
    )?;
    rebase(db, dirty, account)
}

pub fn now() -> Result<i64> {
    Ok(i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis(),
    )?)
}
fn new_id(ids: &mut Ids) -> Result<String> {
    Ok(ids.generate().map_err(anyhow::Error::msg)?.to_string())
}

fn add(db: &Connection, ids: &mut Ids, items: &[Mutation], share: bool) -> Result<()> {
    let mut creators = Creators::default();
    let report = new_id(ids)?;
    let mut batch = String::new();
    let mut size = 0;
    for (place, item) in items.iter().enumerate() {
        let envelope = serde_json::to_value(item)?;
        let name = crate::store::text(&envelope, "name")?;
        ensure!(
            !edits::online(name),
            "this command requires an online request"
        );
        ensure!(
            !share
                || !matches!(
                    name.split('.').next(),
                    Some("defaults" | "view" | "order" | "field")
                ),
            "use the person's own copy"
        );
        let lane = if name == "album.capture" {
            Lane::Capture
        } else {
            Lane::Main
        };
        if size == 0 || size == MAX_BATCH_ITEMS || lane == Lane::Capture {
            batch = new_id(ids)?;
            size = 0;
        }
        let mut dependencies = creators.dependencies(&envelope)?;
        // An album move, including Undo, must leave the source intact if the add fails.
        if place == 1
            && items.len() == 2
            && let (Command::MembershipAdd(to), Command::MembershipRemove(from)) =
                (&items[0].command, &item.command)
            && to.args.album_id == from.args.album_id
        {
            dependencies.push(items[0].mutation_id.clone());
        }
        db.execute("INSERT INTO saves(id,batch,report,place,lane,stamp,envelope,dependencies,stage) VALUES (?,?,?,?,?,?,?,?,'pending')",
            params![item.mutation_id,batch,report,i64::try_from(place)?,lane.key(),now()?,envelope.to_string(),serde_json::to_string(&dependencies)?])?;
        if lane == Lane::Capture {
            size = 0;
        } else {
            size += 1;
        }
    }
    Ok(())
}

fn answer(db: &Connection, account: &str, result: &MutationResult) -> Result<()> {
    let body = serde_json::to_value(&result.outcome)?;
    let mut stage = crate::store::text(&body, "status")?;
    let wait = match &result.outcome {
        Outcome::Known(KnownOutcome::Confirmed(saved)) => {
            stage = "waiting";
            Some(i64::try_from(saved.seq)?)
        }
        Outcome::Known(_) => None,
        Outcome::Unknown(_) => {
            stage = "failed";
            None
        }
    };
    if stage == "conflict" {
        edits::note_conflict(db, account, &result.mutation_id, &body)?;
    }
    ensure!(db.execute("UPDATE saves SET stage=?,answer=?,wait_for=? WHERE id=? AND stage IN ('pending','unconfirmed')",
        params![stage,body.to_string(),wait,result.mutation_id])?==1,"unexpected answer");
    Ok(())
}

impl Store {
    // A caller can lose the stream after the HTTP response. Keep the saved
    // position but signal the delay without submitting that answer again.
    pub(crate) fn due(&self, cutoff: i64) -> Result<()> {
        if self.db.execute("UPDATE saves SET stage=CASE stage WHEN 'pending' THEN 'unconfirmed' ELSE 'delayed' END WHERE stage IN ('pending','waiting') AND sent<=?",[cutoff])?>0 {
            self.publish(&Dirty::default(),HashSet::new())?;
        }
        Ok(())
    }

    /// # Errors
    /// Invalid or duplicate entries roll back the entire enqueue.
    pub fn enqueue(&mut self, items: &[Mutation]) -> Result<()> {
        ensure!(
            self.writable() && !items.is_empty() && self.snapshot().seq.is_some(),
            "collection is not editable"
        );
        let tx = self.db.transaction()?;
        let mut dirty = Dirty::default();
        add(&tx, &mut self.ids, items, self.share.is_some())?;
        rebase(&tx, &mut dirty, &self.paths.account)?;
        tx.commit()?;
        self.publish(&dirty, HashSet::new())
    }

    /// # Errors
    /// Fails if a saved request is corrupt or its prerequisites cannot be read.
    pub fn next(&mut self, lane: Lane) -> Result<Option<Request>> {
        if !self.writable() || self.snapshot().seq.is_none() {
            return Ok(None);
        }
        loop {
            let head:Option<(i64,String)>=self.db.query_row("SELECT clock,batch FROM saves WHERE lane=? AND stage IN ('pending','unconfirmed') ORDER BY clock LIMIT 1",[lane.key()],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
            let Some((clock, batch_id)) = head else {
                return Ok(None);
            };
            if lane==Lane::Capture && self.db.prepare_cached("SELECT 1 FROM saves WHERE lane='main' AND clock<? AND stage IN ('pending','unconfirmed')")?.exists([clock])?{return Ok(None);}
            let mut items: Vec<BatchItem> = Vec::new();
            let mut skipped = Vec::new();
            {
                let mut stmt=self.db.prepare("SELECT envelope,dependencies FROM saves WHERE batch=? AND stage IN ('pending','unconfirmed') ORDER BY clock")?;
                let mut rows = stmt.query([&batch_id])?;
                while let Some(row) = rows.next()? {
                    let mutation: Mutation = serde_json::from_slice(row.get_ref(0)?.as_bytes()?)?;
                    let dependencies: Vec<String> =
                        serde_json::from_slice(row.get_ref(1)?.as_bytes()?)?;
                    let mut depends_on = Vec::new();
                    for dep in dependencies {
                        if items.iter().any(|i| i.mutation.mutation_id == dep) {
                            depends_on.push(dep);
                            continue;
                        }
                        let stage: String = self.db.query_row(
                            "SELECT stage FROM saves WHERE id=?",
                            [&dep],
                            |r| r.get(0),
                        )?;
                        match stage.as_str() {
                            "waiting" | "delayed" | "confirmed" => (),
                            "pending" | "unconfirmed" if skipped.is_empty() => return Ok(None),
                            "pending" | "unconfirmed" => break,
                            _ => {
                                skipped.push(MutationResult {
                                    mutation_id: mutation.mutation_id.clone(),
                                    outcome: serde_json::from_value(
                                        json!({"status":"skipped","dependsOn":dep,"because":stage}),
                                    )?,
                                });
                                break;
                            }
                        }
                    }
                    if !skipped.is_empty() {
                        break;
                    }
                    items.push(BatchItem {
                        mutation,
                        depends_on,
                    });
                }
            }
            if !skipped.is_empty() {
                self.answered(&skipped)?;
                continue;
            }
            self.db.execute(
                "UPDATE saves SET sent=? WHERE batch=? AND sent IS NULL AND stage='pending'",
                params![now()?, &batch_id],
            )?;
            if items.len() == 1
                && let Some(item) = items.pop()
            {
                return Ok(Some(Request::One(Box::new(item.mutation))));
            }
            ensure!(!items.is_empty(), "empty batch");
            return Ok(Some(Request::Many(Batch { batch_id, items })));
        }
    }

    /// # Errors
    /// Fails on an unknown response or if outcomes cannot be stored together.
    pub fn answered(&mut self, results: &[MutationResult]) -> Result<()> {
        let tx = self.db.transaction()?;
        for result in results {
            // Access may have changed while an earlier batch was in flight.
            if self.share.is_some()
                && !tx
                    .prepare_cached("SELECT 1 FROM saves WHERE id=?")?
                    .exists([&result.mutation_id])?
            {
                continue;
            }
            answer(&tx, &self.paths.account, result)?;
        }
        let mut dirty = Dirty::default();
        if let Some(seq) = cursor(&tx)? {
            settle(&tx, &mut dirty, &self.paths.account, seq)?;
        }
        tx.commit()?;
        self.publish(&dirty, HashSet::new())
    }

    /// # Errors
    /// Returns storage errors. The durable envelope and its ID stay unchanged.
    pub fn unconfirmed(&self, request: &Request) -> Result<()> {
        let mut changed = false;
        for id in request.ids() {
            changed |= self.db.execute(
                "UPDATE saves SET stage='unconfirmed' WHERE id=? AND stage='pending'",
                [id],
            )? > 0;
        }
        if changed {
            self.publish(&Dirty::default(), HashSet::new())?;
        }
        Ok(())
    }

    /// # Errors
    /// Only completed items can be dismissed. Their IDs remain available for dependencies.
    pub fn dismiss(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM drafts WHERE id=?", [id])?;
        self.db.execute("UPDATE saves SET dismissed=1 WHERE id=? AND stage NOT IN ('pending','unconfirmed','waiting','delayed')",[id])?;
        self.publish(&Dirty::default(), HashSet::new())
    }

    /// Resolve an addition in place. Pass no replacement to retry its original input,
    /// or an empty slice to dismiss. Keep the original bases on retry.
    ///
    /// # Errors
    /// Storage errors roll back both the new submissions and dismissal.
    pub fn replace_attempt(
        &mut self,
        original: &str,
        replacement: Option<&[Mutation]>,
    ) -> Result<bool> {
        ensure!(
            self.writable() && self.snapshot().seq.is_some(),
            "collection is not editable"
        );
        let tx = self.db.transaction()?;
        let mut old = {
            let mut query = tx.prepare(
                "WITH attempt AS (
                    SELECT id,report FROM saves WHERE id=? AND dismissed=0 AND
                    (stage='failed' OR (? AND (stage='needs_input' OR
                        (stage='confirmed' AND json_type(answer,'$.result.keptLink')='object'))))
                )
                SELECT s.envelope FROM saves s JOIN attempt a ON s.report=a.report
                WHERE s.dismissed=0 AND (s.id=a.id OR
                    (s.stage='skipped' AND a.id IN (SELECT value FROM json_each(s.dependencies))))
                ORDER BY s.place",
            )?;
            let mut rows = query.query(params![original, replacement.is_some()])?;
            let mut old = Vec::<Mutation>::new();
            while let Some(row) = rows.next()? {
                old.push(serde_json::from_slice(row.get_ref(0)?.as_bytes()?)?);
            }
            old
        };
        if old.is_empty() {
            return Ok(false);
        }
        // Resolving a kept-link prompt leaves the successful addition in the report.
        let kept = tx.execute(
            "UPDATE saves SET answer=json_set(answer,'$.result.keptLink',null)
            WHERE id=? AND stage='confirmed'",
            [original],
        )?;
        for item in old.iter().skip(kept) {
            tx.execute(
                "UPDATE saves SET dismissed=1 WHERE id=?",
                [&item.mutation_id],
            )?;
        }
        let items = if let Some(items) = replacement {
            items
        } else {
            for item in &mut old {
                item.mutation_id = new_id(&mut self.ids)?;
            }
            &old
        };
        if let Some(first) = items.first() {
            add(&tx, &mut self.ids, items, self.share.is_some())?;
            // Persist both steps of the confirmed same-release decision together.
            if let [remove, restore] = items
                && matches!(
                    (&remove.command, &restore.command),
                    (Command::AlbumDelete(_), Command::TrashRecover(_))
                )
            {
                tx.execute(
                    "UPDATE saves SET dependencies=json_array(?) WHERE id=?",
                    params![remove.mutation_id, restore.mutation_id],
                )?;
            }
            // Leave room for optional fields if a manual entry replaces one failed link.
            let extra = i64::try_from(items.len() + kept - 1)?;
            tx.execute("UPDATE saves SET place=place+? WHERE report=(SELECT report FROM saves WHERE id=?) AND place>(SELECT place FROM saves WHERE id=?)",params![extra,original,original])?;
            tx.execute("UPDATE saves SET report=(SELECT report FROM saves WHERE id=?),place=place+?+(SELECT place FROM saves WHERE id=?) WHERE report=(SELECT report FROM saves WHERE id=?)",params![original,i64::try_from(kept)?,original,first.mutation_id])?;
        }
        let mut dirty = Dirty::default();
        rebase(&tx, &mut dirty, &self.paths.account)?;
        tx.commit()?;
        self.publish(&dirty, HashSet::new())?;
        Ok(true)
    }

    /// Replace a capture prompt or failure in its report without losing the link on restart.
    /// A second click on a stale prompt is harmless.
    ///
    /// # Errors
    /// Rejects a different capture or an invalid answer. Storage errors roll back both changes.
    pub fn answer_capture(&mut self, original: &str, replacement: &Mutation) -> Result<bool> {
        ensure!(
            self.writable() && self.snapshot().seq.is_some(),
            "collection is not editable"
        );
        let tx = self.db.transaction()?;
        let raw: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT envelope,json_extract(answer,'$.need') FROM saves
             WHERE id=? AND lane='capture' AND stage IN ('needs_input','failed') AND dismissed=0",
                [original],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((raw, need)) = raw else {
            return Ok(false);
        };
        let before: serde_json::Value = serde_json::from_str(&raw)?;
        let after = serde_json::to_value(replacement)?;
        ensure!(
            after["name"] == "album.capture"
                && ["albumId", "listId", "link"]
                    .into_iter()
                    .all(|key| before["args"][key] == after["args"][key]),
            "capture changed"
        );
        let args = &after["args"];
        // An identified release can itself need details, for example a missing year (TS-26).
        let valid = match need.as_deref() {
            Some("match") => args["details"].is_object() || args["releaseGroupId"].is_string(),
            Some("details") => {
                args["details"].is_object()
                    && args["releaseGroupId"] == before["args"]["releaseGroupId"]
            }
            None => before["args"] == *args,
            Some(_) => false,
        };
        ensure!(valid, "unexpected capture decision");
        add(
            &tx,
            &mut self.ids,
            std::slice::from_ref(replacement),
            self.share.is_some(),
        )?;
        tx.execute("UPDATE saves SET (report,place)=(SELECT report,place FROM saves WHERE id=?) WHERE id=?",[original,&replacement.mutation_id])?;
        tx.execute("UPDATE saves SET dismissed=1 WHERE id=?", [original])?;
        tx.commit()?;
        self.publish(&Dirty::default(), HashSet::new())?;
        Ok(true)
    }

    /// # Errors
    /// Resubmits reviewed attempts atomically, each with a fresh ID and current base.
    pub fn resubmit(&mut self, ids: &[String]) -> Result<Vec<Resubmitted>> {
        ensure!(
            self.writable() && self.snapshot().seq.is_some(),
            "collection is not editable"
        );
        let tx = self.db.transaction()?;
        let mut results = Vec::new();
        let mut next = Vec::new();
        for id in ids {
            let raw:String=tx.query_row("SELECT envelope FROM saves WHERE id=? AND stage IN ('failed','conflict','skipped') AND dismissed=0",[id],|r|r.get(0))?;
            let result =
                match edits::refresh(&tx, &self.paths.account, serde_json::from_str(&raw)?)? {
                    Retry::Gone => Resubmitted::Gone,
                    Retry::Unchanged => Resubmitted::Unchanged,
                    Retry::New(mut message) => {
                        let id = new_id(&mut self.ids)?;
                        message["mutationId"] = json!(id);
                        next.push(serde_json::from_value(message)?);
                        Resubmitted::Sent(id)
                    }
                };
            if result != Resubmitted::Gone {
                tx.execute("UPDATE saves SET dismissed=1 WHERE id=?", [id])?;
            }
            results.push(result);
        }
        add(&tx, &mut self.ids, &next, self.share.is_some())?;
        for (original, result) in ids.iter().zip(&results) {
            if let Resubmitted::Sent(fresh) = result {
                tx.execute("UPDATE saves SET (report,place)=(SELECT report,place FROM saves WHERE id=?) WHERE id=?",[original,fresh])?;
                reconnect_skipped(&tx, original, fresh)?;
            }
        }
        let mut dirty = Dirty::default();
        rebase(&tx, &mut dirty, &self.paths.account)?;
        tx.commit()?;
        self.publish(&dirty, HashSet::new())?;
        Ok(results)
    }
}

/// A decision about saved attempts on this device.
#[derive(Debug, Clone)]
pub enum Resolution {
    Dismiss(String),
    Apply(String, serde_json::Value),
    Retry(Vec<String>),
}
impl Store {
    /// Must run under the session's writer lock. Rebuild the preview under that
    /// same lock so a newly arrived edit can never silently become the base.
    /// # Errors
    /// Fails for storage errors, corrupted attempts or missing write access.
    pub fn resolve(&mut self, choice: Resolution) -> Result<bool> {
        match choice {
            Resolution::Dismiss(id) => {
                self.dismiss(&id)?;
                Ok(true)
            }
            Resolution::Apply(id, expected) => {
                let snapshot = self.snapshot();
                let Some(save) = snapshot
                    .saves()?
                    .into_iter()
                    .find(|s| s.mutation.mutation_id == id && s.stage == Stage::Conflict)
                else {
                    return Ok(false);
                };
                if snapshot.comparison(&save)? != Retry::New(expected) {
                    return Ok(false);
                }
                Ok(matches!(
                    self.resubmit(&[id])?.first(),
                    Some(Resubmitted::Sent(_))
                ))
            }
            Resolution::Retry(ids) => self.retry_failed(&ids),
        }
    }

    // Only failed roots and their blocked dependents get new IDs. Keep every
    // original CAS base and dependency, including moves and explicit restores.
    fn retry_failed(&mut self, ids: &[String]) -> Result<bool> {
        ensure!(
            self.writable() && self.snapshot().seq.is_some(),
            "collection is not editable"
        );
        let tx = self.db.transaction()?;
        let mut mapping = BTreeMap::new();
        let mut next = vec![];
        let mut dependencies = vec![];
        let mut selected = ids.iter().collect::<HashSet<_>>();
        let mut rows=tx.prepare("SELECT id,stage,envelope,dependencies FROM saves WHERE dismissed=0 AND stage IN ('failed','skipped') ORDER BY report,place,clock")?;
        let mut cursor = rows.query([])?;
        while let Some(row) = cursor.next()? {
            let old: String = row.get(0)?;
            let stage: String = row.get(1)?;
            let mut deps: Vec<String> = serde_json::from_slice(row.get_ref(3)?.as_bytes()?)?;
            let asked = selected.remove(&old);
            if !(asked || stage == "skipped" && deps.iter().any(|id| mapping.contains_key(id))) {
                continue;
            }
            let mut ready = true;
            for dep in &mut deps {
                if let Some(new) = mapping.get(dep) {
                    dep.clone_from(new);
                } else if !tx
                    .prepare_cached("SELECT 1 FROM saves WHERE id=? AND stage='confirmed'")?
                    .exists([dep.as_str()])?
                {
                    ready = false;
                }
            }
            let mut item: Mutation = serde_json::from_slice(row.get_ref(2)?.as_bytes()?)?;
            if !ready || !can_retry(&item) {
                // A second prerequisite can still be unresolved. Keep the
                // replacements that did succeed for a later retry.
                tx.execute(
                    "UPDATE saves SET dependencies=? WHERE id=?",
                    params![serde_json::to_string(&deps)?, old],
                )?;
                continue;
            }
            item.mutation_id = new_id(&mut self.ids)?;
            mapping.insert(old, item.mutation_id.clone());
            next.push(item);
            dependencies.push(deps);
        }
        drop(cursor);
        drop(rows);
        if next.is_empty() {
            return Ok(false);
        }
        add(&tx, &mut self.ids, &next, self.share.is_some())?;
        for (item, deps) in next.iter().zip(dependencies) {
            tx.execute(
                "UPDATE saves SET dependencies=? WHERE id=?",
                params![serde_json::to_string(&deps)?, item.mutation_id],
            )?;
        }
        for (old, new) in mapping {
            tx.execute("UPDATE saves SET dismissed=1 WHERE id=?", [&old])?;
            tx.execute("UPDATE saves SET (report,place)=(SELECT report,place FROM saves WHERE id=?) WHERE id=?",params![old,new])?;
        }
        let mut dirty = Dirty::default();
        rebase(&tx, &mut dirty, &self.paths.account)?;
        tx.commit()?;
        self.publish(&dirty, HashSet::new())?;
        Ok(true)
    }
}

// A blocked step still needs the replacement to succeed before it can run.
fn reconnect_skipped(db: &Connection, original: &str, fresh: &str) -> Result<()> {
    let mut statement=db.prepare("SELECT id,dependencies FROM saves WHERE dismissed=0 AND stage='skipped' AND report=(SELECT report FROM saves WHERE id=?)")?;
    let rows = statement
        .query_map([original], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, raw) in rows {
        let mut deps: Vec<String> = serde_json::from_str(&raw)?;
        for dep in &mut deps {
            if dep == original {
                fresh.clone_into(dep);
            }
        }
        db.execute(
            "UPDATE saves SET dependencies=? WHERE id=?",
            params![serde_json::to_string(&deps)?, id],
        )?;
    }
    Ok(())
}

/// Operations with a potentially broader scope must be confirmed again
/// from their original screens before submitting a fresh request.
#[must_use]
pub const fn can_retry(item: &Mutation) -> bool {
    !matches!(
        item.command,
        Command::ContainerDelete(_)
            | Command::AlbumDelete(_)
            | Command::TrashPurge(_)
            | Command::FieldDelete(_)
            | Command::FieldRemoveOption(_)
            | Command::ContainerMove(_)
            | Command::TrashRecover(_)
    )
}
