//! Reusable title, artist and container index for the locally visible collection.
use crate::{
    normalize::{SearchText, compare, latin_key, search_key},
    tree::Tree,
    wire::{Album, Container, ContainerKind, Membership},
};
use std::collections::HashMap;

#[derive(Debug)]
struct Entry<'a> {
    id: &'a str,
    text: SearchText,
    artist: Option<SearchText>,
}
#[derive(Debug)]
pub struct Index<'a> {
    folders: Vec<Entry<'a>>,
    lists: Vec<Entry<'a>>,
    albums: Vec<Entry<'a>>,
    tree: Tree<'a>,
    memberships: HashMap<&'a str, Vec<&'a str>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Page<'a> {
    pub total: usize,
    pub ids: Vec<&'a str>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Results<'a> {
    pub folders: Page<'a>,
    pub lists: Page<'a>,
    pub albums: Page<'a>,
}

pub type Candidate<'id, 'text> = (&'id str, &'text SearchText, Option<&'text SearchText>);

/// Rank the engine's incremental name index with the same comparisons as a borrowed snapshot.
pub fn rank<'id, 'text>(
    entries: impl Iterator<Item = Candidate<'id, 'text>>,
    key: &str,
    limit: usize,
) -> Page<'id> {
    if key.is_empty() {
        return Page {
            total: 0,
            ids: vec![],
        };
    }
    top(matches(entries, key), limit)
}

pub type Match<'id, 'text> = (u8, Candidate<'id, 'text>);
/// Score one immutable shard. The final ordering is independent of shard order.
pub fn matches<'id, 'text>(
    entries: impl Iterator<Item = Candidate<'id, 'text>>,
    key: &str,
) -> Vec<Match<'id, 'text>> {
    entries
        .filter_map(|row| {
            let title = row.1.tier(key);
            if title == Some(0) {
                return Some((0, row));
            }
            let artist = row.2.and_then(|v| v.tier(key));
            Some((title.into_iter().chain(artist).min()?, row))
        })
        .collect()
}
/// Select a single global preview from the scored rows.
pub fn top<'id>(mut found: Vec<Match<'id, '_>>, limit: usize) -> Page<'id> {
    let by_rank = |(ta, a): &(u8, Candidate<'_, '_>), (tb, b): &(u8, Candidate<'_, '_>)| {
        ta.cmp(tb)
            .then_with(|| compare(&a.1.key, &b.1.key))
            .then_with(|| compare(a.2.map_or("", |t| &t.key), b.2.map_or("", |t| &t.key)))
            .then_with(|| a.0.cmp(b.0))
    };
    let total = found.len();
    if total > limit {
        found.select_nth_unstable_by(limit, by_rank);
        found.truncate(limit);
    }
    found.sort_unstable_by(by_rank);
    Page {
        total,
        ids: found.into_iter().map(|(_, row)| row.0).collect(),
    }
}

/// Order a display path by its search key, then by list ID (DS-75).
pub fn sort_paths<T>(paths: &mut [(String, impl Ord, T)]) {
    paths.sort_unstable_by(|a, b| compare(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
}

fn page<'a>(entries: &[Entry<'a>], key: &str, limit: usize) -> Page<'a> {
    rank(
        entries
            .iter()
            .map(|row| (row.id, &row.text, row.artist.as_ref())),
        key,
        limit,
    )
}

impl<'a> Index<'a> {
    pub fn new(
        containers: &'a [Container],
        albums: &'a [Album],
        memberships: &'a [Membership],
    ) -> Self {
        let mut index = Self {
            tree: Tree::new(containers),
            folders: vec![],
            lists: vec![],
            albums: vec![],
            memberships: HashMap::new(),
        };
        for c in containers {
            let group = if c.kind == ContainerKind::Folder {
                &mut index.folders
            } else {
                &mut index.lists
            };
            group.push(Entry {
                id: &c.id,
                text: SearchText::new(&c.name),
                artist: None,
            });
        }
        for a in albums {
            index.albums.push(Entry {
                id: &a.id,
                text: SearchText::new(&a.title),
                artist: Some(SearchText::new(&a.artist_credit)),
            });
        }
        for m in memberships {
            index
                .memberships
                .entry(&m.album_id)
                .or_default()
                .push(&m.list_id);
        }
        index
    }
    pub fn find(&self, query: &str, limit: usize) -> Results<'a> {
        let key = latin_key(query);
        Results {
            folders: page(&self.folders, &key, limit),
            lists: page(&self.lists, &key, limit),
            albums: page(&self.albums, &key, limit),
        }
    }
    pub fn path(&self, id: &str) -> Vec<&'a str> {
        self.tree
            .path(id)
            .into_iter()
            .map(|c| c.name.as_str())
            .collect()
    }
    pub fn lists(&self, album: &str) -> Vec<Vec<&'a str>> {
        let mut paths: Vec<_> = self
            .memberships
            .get(album)
            .into_iter()
            .flatten()
            .map(|id| (self.path(id), id))
            .filter(|(p, _)| !p.is_empty())
            .map(|(p, id)| (search_key(&p.join(" › ")), id, p))
            .collect();
        sort_paths(&mut paths);
        paths.into_iter().map(|(_, _, p)| p).collect()
    }
}
