use crate::{
    locked,
    outbox::{Report, Save},
};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tonaris_core::{
    normalize::{SearchText, latin_key},
    search::{self, rank},
};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Device {
    pub last_view: Option<String>,
    pub selected_album: Option<String>,
    pub scroll_offset: i32,
    pub show_lists: Option<bool>,
    pub sidebar_width: Option<u16>,
    pub panel_width: Option<u16>,
    pub sidebar_hidden: bool,
    pub panel_hidden: bool,
    pub editing: bool,
    pub expanded: Vec<String>,
    pub window: Option<[i32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Owned,
    Checking,
    Edit,
    View,
    Lost,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Stopped,
    Connecting,
    CatchingUp(usize),
    Live,
    Reconnecting,
    SignedOut,
}

type Rows = Arc<Vec<Value>>;
#[derive(Debug, Hash, PartialEq, Eq, Clone)]
pub enum Query {
    Id(String, String),
    Kind(String),
    Group(String, String),
    Lists(String),
    Unsorted,
}
impl Query {
    fn fetch(&self, db: &Connection) -> Result<Rows> {
        let (filter, kind, key) = match self {
            Self::Id(kind, key) => ("kind=?1 AND id=?2", kind.as_str(), key.as_str()),
            Self::Kind(kind) => ("kind=?1 AND ?2=''", kind.as_str(), ""),
            Self::Group(kind, key) => ("kind=?1 AND owner=?2", kind.as_str(), key.as_str()),
            Self::Lists(key) => ("kind=?1 AND target=?2", "membership", key.as_str()),
            Self::Unsorted => (
                "kind=?1 AND NOT EXISTS(SELECT 1 FROM records m WHERE m.kind=?2 AND m.target=records.id AND m.visible!='null') ORDER BY id DESC",
                "album",
                "membership",
            ),
        };
        let mut stmt = db.prepare_cached(&format!(
            "SELECT visible FROM records WHERE visible!='null' AND {filter}"
        ))?;
        let mut rows = stmt.query([kind, key])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            found.push(serde_json::from_slice(row.get_ref(0)?.as_bytes()?)?);
        }
        Ok(Arc::new(found))
    }
}

#[derive(Debug, Default)]
pub struct Dirty {
    pub all: bool,
    pub queries: HashSet<Query>,
    pub names: HashSet<(String, String)>,
}
impl Dirty {
    pub fn touch(&mut self, kind: &str, id: &str, owner: &str, target: &str) {
        if self.all {
            return;
        }
        self.queries.insert(Query::Kind(kind.into()));
        self.queries.insert(Query::Id(kind.into(), id.into()));
        self.queries.insert(Query::Group(kind.into(), owner.into()));
        if kind == "membership" {
            self.queries.insert(Query::Lists(target.into()));
        }
        if matches!(kind, "album" | "membership") {
            self.queries.insert(Query::Unsorted);
        }
        if matches!(kind, "album" | "container") {
            self.names.insert((kind.into(), id.into()));
        }
    }
}

#[derive(Debug, Clone)]
struct Name {
    id: String,
    group: String,
    title: SearchText,
    artist: Option<SearchText>,
}
impl Name {
    fn new(id: String, group: String, title: &str, artist: Option<&str>) -> Self {
        Self {
            id,
            group,
            title: SearchText::new(title),
            artist: artist.map(SearchText::new),
        }
    }
}

// Shards let one title change without cloning or normalizing the entire index.
const SHARDS: usize = 256;
// Keep albums and containers in disjoint buckets. Looking up the two smaller
// groups should never scan all the album names.
const fn buckets(albums: bool) -> std::ops::Range<usize> {
    if albums {
        0..SHARDS
    } else {
        SHARDS..(SHARDS * 2)
    }
}
fn partition(id: &str) -> usize {
    id.bytes()
        .rev()
        .take(6)
        .fold(0usize, |n, b| (n * 31 + usize::from(b)) % SHARDS)
}
#[derive(Debug, Clone)]
struct Names(Vec<Arc<Vec<Name>>>);
impl Names {
    fn load(db: &Connection) -> Result<Self> {
        let mut result = Self((0..SHARDS * 2).map(|_| Arc::new(Vec::new())).collect());
        let mut stmt=db.prepare("SELECT id,coalesce(json_extract(visible,'$.kind'),'album'),coalesce(json_extract(visible,'$.title'),json_extract(visible,'$.name')),json_extract(visible,'$.artistCredit') FROM records WHERE kind IN ('album','container') AND visible!='null'")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let group: String = row.get(1)?;
            let slot = buckets(group == "album").start + partition(&id);
            Arc::make_mut(&mut result.0[slot]).push(Name::new(
                id,
                group,
                row.get_ref(2)?.as_str()?,
                row.get_ref(3)?.as_str_or_null()?,
            ));
        }
        Ok(result)
    }
    fn update(&mut self, db: &Connection, kind: &str, id: &str) -> Result<()> {
        let bucket = Arc::make_mut(&mut self.0[buckets(kind == "album").start + partition(id)]);
        bucket.retain(|n| n.id != id || (n.group == "album") != (kind == "album"));
        if let Some(item) = Query::Id(kind.into(), id.into()).fetch(db)?.first() {
            bucket.push(Name::new(
                id.into(),
                item["kind"].as_str().unwrap_or("album").into(),
                item["title"]
                    .as_str()
                    .or_else(|| item["name"].as_str())
                    .unwrap_or_default(),
                item["artistCredit"].as_str(),
            ));
        }
        Ok(())
    }
}

#[derive(Default, Debug, Clone)]
struct Indexes {
    groups: HashMap<Query, Rows>,
    names: Option<Names>,
}
#[derive(Debug)]
struct Read {
    db: Connection,
    index: Indexes,
}

#[derive(Debug, Clone)]
pub struct CollectionSnapshot {
    pub seq: Option<u64>,
    pub last_sync: Option<i64>,
    pub(crate) awaiting: Option<u64>,
    pub device: Device,
    pub status: Status,
    pub access: Access,
    pub elsewhere: Arc<HashSet<String>>,
    read: Arc<Mutex<Read>>,
    epoch: Arc<AtomicU64>,
    revision: u64,
}

impl CollectionSnapshot {
    pub(crate) fn pin(
        path: &Path,
        access: Access,
        epoch: &Arc<AtomicU64>,
        previous: Option<&Self>,
        dirty: &Dirty,
        elsewhere: HashSet<String>,
    ) -> Result<Self> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Self::from_db(db, access, epoch, previous, dirty, elsewhere)
    }

    pub(crate) fn from_db(
        db: Connection,
        access: Access,
        epoch: &Arc<AtomicU64>,
        previous: Option<&Self>,
        dirty: &Dirty,
        elsewhere: HashSet<String>,
    ) -> Result<Self> {
        db.execute_batch("BEGIN")?;
        // The first read pins this transaction to the exact WAL commit.
        let (seq, device): (Option<i64>, String) =
            db.query_row("SELECT seq,device FROM meta", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
        let seq = seq.map(u64::try_from).transpose()?;
        let mut index = Indexes::default();
        if let Some(last) = previous
            && !dirty.all
        {
            index = locked(&last.read)?.index.clone();
            for key in &dirty.queries {
                index.groups.remove(key);
            }
            if let Some(names) = &mut index.names {
                for (kind, id) in &dirty.names {
                    names.update(&db, kind, id)?;
                }
            }
        }
        Ok(Self {
            seq,
            last_sync: db.query_row("SELECT max(finished) FROM last_sync", [], |row| row.get(0))?,
            awaiting: db
                .query_row(
                    "SELECT max(wait_for) FROM saves WHERE stage IN ('delayed','waiting')",
                    [],
                    |r| r.get::<_, Option<i64>>(0),
                )?
                .map(u64::try_from)
                .transpose()?,
            device: serde_json::from_str(&device)?,
            status: previous.map_or(Status::Stopped, |s| s.status),
            access,
            elsewhere: Arc::new(elsewhere),
            read: Arc::new(Mutex::new(Read { db, index })),
            epoch: epoch.clone(),
            revision: epoch.load(Ordering::Acquire),
        })
    }
    pub(crate) fn invalidate(&self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }
    fn check(&self) -> Result<()> {
        ensure!(
            self.epoch.load(Ordering::Acquire) == self.revision
                && !matches!(self.access, Access::Checking | Access::Lost)
                && self.status != Status::SignedOut,
            "collection unavailable"
        );
        Ok(())
    }
    fn rows(&self, query: Query) -> Result<Rows> {
        self.check()?;
        let mut read = locked(&self.read)?;
        if let Some(hit) = read.index.groups.get(&query) {
            return Ok(hit.clone());
        }
        let rows = query.fetch(&read.db)?;
        if read.index.groups.len() >= 2048 {
            read.index.groups.clear();
        }
        read.index.groups.insert(query, rows.clone());
        drop(read);
        Ok(rows)
    }
    /// # Errors
    /// These reads can fail on revoked access, invalid stored records or database errors.
    pub fn record<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Result<Option<T>> {
        self.rows(Query::Id(kind.into(), id.into()))?
            .first()
            .map(T::deserialize)
            .transpose()
            .map_err(Into::into)
    }
    /// # Errors
    /// Returns storage or access errors.
    pub fn all(&self, kind: &str) -> Result<Rows> {
        self.rows(Query::Kind(kind.into()))
    }
    /// Children of a folder, entries in a list, links and field values of an album or positions in a view.
    /// # Errors
    /// Returns storage or access errors.
    pub fn group(&self, kind: &str, key: &str) -> Result<Rows> {
        self.rows(Query::Group(kind.into(), key.into()))
    }
    /// # Errors
    /// Returns storage or access errors.
    pub fn memberships(&self, album: &str) -> Result<Rows> {
        self.rows(Query::Lists(album.into()))
    }
    /// # Errors
    /// Returns storage or access errors.
    pub fn unsorted(&self) -> Result<Rows> {
        self.rows(Query::Unsorted)
    }
    /// # Errors
    /// Returns storage or access errors.
    pub fn count(&self, kind: &str, group: &str) -> Result<usize> {
        Ok(self.group(kind, group)?.len())
    }
    /// # Errors
    /// Returns storage or access errors.
    pub fn saves(&self) -> Result<Vec<Save>> {
        self.check()?;
        crate::outbox::saves(&locked(&self.read)?.db)
    }
    /// # Errors
    /// Returns storage or access errors.
    pub fn reports(&self) -> Result<Vec<Report>> {
        self.check()?;
        crate::outbox::reports(&locked(&self.read)?.db)
    }

    /// The exact replacement the user would submit by choosing Apply mine.
    /// # Errors
    /// Returns storage, permission and decoding errors.
    pub fn comparison(&self, save: &Save) -> Result<crate::Comparison> {
        self.check()?;
        ensure!(save.stage == crate::Stage::Conflict, "not a conflict");
        let read = locked(&self.read)?;
        let account: String = read.db.query_row(
            "SELECT coalesce((SELECT id FROM records WHERE kind='defaults' LIMIT 1),'')",
            [],
            |row| row.get(0),
        )?;
        let result =
            crate::edits::refresh(&read.db, &account, serde_json::to_value(&save.mutation)?);
        drop(read);
        result
    }
    /// Only the in-memory demo stores trashed album details locally.
    /// # Errors
    /// Fails for a server-backed collection or invalid demo records.
    pub fn demo_trashed_fields(&self) -> Result<Vec<Value>> {
        self.check()?;
        let read = locked(&self.read)?;
        let mut query = read
            .db
            .prepare("SELECT body FROM recycled WHERE kind='fieldValue'")?;
        let rows = query
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|r| Ok(serde_json::from_str(&r?)?))
            .collect::<Result<_>>()?;
        drop(query);
        drop(read);
        Ok(rows)
    }

    /// One scan for the list badges, without decoding album or membership records.
    /// # Errors
    /// Returns storage or access errors.
    pub fn list_counts(&self) -> Result<HashMap<String, usize>> {
        self.check()?;
        let read = locked(&self.read)?;
        let mut query=read.db.prepare("SELECT owner,count(*) FROM records WHERE kind='membership' AND visible!='null' GROUP BY owner")?;
        let pairs = query
            .query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)?)))?
            .map(|pair| {
                let (key, n) = pair?;
                Ok((key, usize::try_from(n)?))
            })
            .collect::<Result<_>>()?;
        drop(query);
        drop(read);
        Ok(pairs)
    }

    /// Counting albums does not load their full records into the window.
    /// # Errors
    /// Fails for an invalidated snapshot or storage errors.
    pub fn album_count(&self) -> Result<i64> {
        self.check()?;
        Ok(locked(&self.read)?.db.query_row(
            "SELECT count(*) FROM records WHERE kind='album' AND visible!='null'",
            [],
            |r| r.get(0),
        )?)
    }

    /// Local input only. These attempts cannot be sent again automatically.
    /// # Errors
    /// Returns storage errors or rejects a snapshot from a previous session.
    pub fn interrupted(&self) -> Result<Vec<crate::Draft>> {
        ensure!(
            self.epoch.load(Ordering::Acquire) == self.revision && self.status != Status::SignedOut,
            "session ended"
        );
        crate::drafts::read(&locked(&self.read)?.db)
    }
    /// Build the name index once on a background worker.
    /// # Errors
    /// Returns storage or access errors.
    pub fn prepare_search(&self) -> Result<()> {
        self.check()?;
        let mut read = locked(&self.read)?;
        if read.index.names.is_none() {
            read.index.names = Some(Names::load(&read.db)?);
        }
        drop(read);
        Ok(())
    }
    /// # Errors
    /// Returns storage or access errors. The result is the total and the highest ranked IDs.
    pub fn search(&self, group: &str, query: &str, limit: usize) -> Result<(usize, Vec<String>)> {
        self.prepare_search()?;
        let names = locked(&self.read)?.index.names.clone();
        let key = latin_key(query);
        if group == "album"
            && !key.is_empty()
            && let Some(names) = &names
        {
            let shards = &names.0[buckets(true)];
            if shards.iter().map(|b| b.len()).sum::<usize>() > 12_000 {
                return album_search(shards, &key, limit);
            }
        }
        let rows = names
            .iter()
            .flat_map(|n| n.0[buckets(group == "album")].iter())
            .flat_map(|b| b.iter())
            .filter(|n| group == "album" || n.group == group);
        let page = rank(
            rows.map(|n| (n.id.as_str(), &n.title, n.artist.as_ref())),
            &key,
            limit,
        );
        Ok((
            page.total,
            page.ids.into_iter().map(str::to_owned).collect(),
        ))
    }
}

// Parallelize the expensive match step on large libraries. Shards borrow the
// pinned snapshot and the core applies the web tie-breaks once to all matches.
fn album_search(
    shards: &[Arc<Vec<Name>>],
    key: &str,
    limit: usize,
) -> Result<(usize, Vec<String>)> {
    std::thread::scope(|scope| {
        let mut jobs = vec![];
        for part in shards.chunks(SHARDS / 4) {
            jobs.push(std::thread::Builder::new().spawn_scoped(scope, move || {
                let rows = part
                    .iter()
                    .flat_map(|b| b.iter())
                    .map(|n| (n.id.as_str(), &n.title, n.artist.as_ref()));
                search::matches(rows, key)
            })?);
        }
        let mut all = vec![];
        for job in jobs {
            all.extend(
                job.join()
                    .map_err(|_| anyhow::anyhow!("search worker failed"))?,
            );
        }
        let page = search::top(all, limit);
        Ok((
            page.total,
            page.ids.into_iter().map(str::to_owned).collect(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_shards_have_one_preview_and_order() -> Result<()> {
        let mut shards = (0..SHARDS).map(|_| Arc::new(vec![])).collect::<Vec<_>>();
        for i in 0..SHARDS {
            let id = i.to_string();
            Arc::make_mut(&mut shards[partition(&id)]).push(Name::new(
                id,
                "album".into(),
                if i % 3 == 0 { "Night" } else { "Open night" },
                Some(if i % 5 == 0 { "Björk" } else { "Day" }),
            ));
        }
        for (query, limit) in [("night", 8), ("bjork", 8), ("night", usize::MAX), ("a", 0)] {
            let (total, ids) = album_search(&shards, query, limit)?;
            let single = rank(
                shards
                    .iter()
                    .flat_map(|b| b.iter())
                    .map(|n| (n.id.as_str(), &n.title, n.artist.as_ref())),
                query,
                limit,
            );
            assert_eq!(total, single.total);
            assert_eq!(ids, single.ids);
        }
        Ok(())
    }
}
