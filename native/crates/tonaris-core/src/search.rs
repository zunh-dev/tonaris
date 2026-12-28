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

fn page<'a>(entries: &[Entry<'a>], key: &str, limit: usize) -> Page<'a> {
    let mut found: Vec<_> = entries
        .iter()
        .filter_map(|row| {
            let title = row.text.tier(key);
            let artist = row.artist.as_ref().and_then(|v| v.tier(key));
            let tier = title.into_iter().chain(artist).min()?;
            Some((tier, row))
        })
        .collect();
    let by_rank = |(ta, a): &(u8, &Entry<'_>), (tb, b): &(u8, &Entry<'_>)| {
        ta.cmp(tb)
            .then_with(|| compare(&a.text.key, &b.text.key))
            .then_with(|| {
                compare(
                    a.artist.as_ref().map_or("", |t| &t.key),
                    b.artist.as_ref().map_or("", |t| &t.key),
                )
            })
            .then_with(|| a.id.cmp(b.id))
    };
    let total = found.len();
    if total > limit {
        found.select_nth_unstable_by(limit, by_rank);
        found.truncate(limit);
    }
    found.sort_unstable_by(by_rank);
    Page {
        total,
        ids: found.into_iter().map(|(_, row)| row.id).collect(),
    }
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
        paths.sort_unstable_by(|a, b| compare(&a.0, &b.0).then_with(|| a.1.cmp(b.1)));
        paths.into_iter().map(|(_, _, p)| p).collect()
    }
}
