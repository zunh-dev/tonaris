//! The local index returns IDs. Only visible results need titles, artwork and paths.
use crate::{backend, navigation::Catalog};

use std::collections::HashSet;
use tonaris_sync::{
    Client, CollectionSnapshot,
    core::{
        normalize::{matches, search_key},
        search::sort_paths,
        wire::{SEARCH_LENGTH, SEARCH_LIMIT, SEARCH_PREVIEW, SearchResults, SharedSnapshot},
    },
};

pub const PREVIEW: usize = SEARCH_PREVIEW;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Group {
    Recent,
    Folders,
    Lists,
    Albums,
    Shared,
    Commands,
}
impl Group {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Folders => "Folders",
            Self::Lists => "Lists",
            Self::Albums => "Albums",
            Self::Shared => "Shared with me",
            Self::Commands => "Commands",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Target {
    Item(String),
    Album(String),
    Shared(Box<SharedResult>),
    Command(Command),
    Expand(Group, usize),
}
#[derive(Default)]
pub struct Results {
    pub items: Vec<(Group, Target)>,
}
impl Results {
    pub fn group(
        &mut self,
        group: Group,
        items: impl Iterator<Item = Target>,
        total: usize,
        expanded: &HashSet<Group>,
    ) {
        let n = if expanded.contains(&group) {
            total
        } else {
            PREVIEW
        };
        self.items.extend(items.take(n).map(|row| (group, row)));
        if n < total {
            self.items.push((group, Target::Expand(group, total)));
        }
    }
    pub fn owned(
        copy: &CollectionSnapshot,
        query: &str,
        expanded: &HashSet<Group>,
    ) -> anyhow::Result<Self> {
        let mut results = Self::default();
        for (group, kind) in [
            (Group::Folders, "folder"),
            (Group::Lists, "list"),
            (Group::Albums, "album"),
        ] {
            let limit = if expanded.contains(&group) {
                usize::MAX
            } else {
                PREVIEW
            };
            let (total, ids) = copy.search(kind, query, limit)?;
            let targets = ids.into_iter().map(|id| {
                if group == Group::Albums {
                    Target::Album(id)
                } else {
                    Target::Item(id)
                }
            });
            results.group(group, targets, total, expanded);
        }
        Ok(results)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Go(&'static str),
    Toggle,
    Sidebar,
    Create(bool),
    Rename,
    Move,
    Add,
    Shortcuts,
    Display,
    Layout(&'static str),
    Sort(&'static str),
}
impl Command {
    pub const ALL: &'static [Self] = &[
        Self::Add,
        Self::Toggle,
        Self::Display,
        Self::Go("unsorted"),
        Self::Go("trash"),
        Self::Go("history"),
        Self::Go("map"),
        Self::Go("settings"),
        Self::Shortcuts,
        Self::Sidebar,
        Self::Create(false),
        Self::Create(true),
        Self::Rename,
        Self::Move,
        Self::Layout("grid"),
        Self::Layout("rows"),
        Self::Layout("gatefold"),
        Self::Sort("year"),
        Self::Sort("created"),
        Self::Sort("name"),
        Self::Sort("manual"),
        Self::Go("root"),
        Self::Go("shared"),
        Self::Go("activity"),
        Self::Go("people"),
        Self::Go("invitations"),
        Self::Go("approvals"),
    ];
    pub fn label(self, catalog: &Catalog) -> String {
        match self {
            Self::Go(id) => format!(
                "Go to {}",
                catalog.items.get(id).map_or(id, |i| i.name.as_str())
            ),
            Self::Layout(name) => format!("Switch to {name}"),
            Self::Sort("manual") => "Sort manually".into(),
            Self::Sort("created") => "Sort by creation date".into(),
            Self::Sort(name) => format!("Sort by {name}"),
            Self::Sidebar => "Toggle sidebar".into(),
            Self::Create(true) => "New folder".into(),
            Self::Create(false) => "New list".into(),
            Self::Rename => "Rename".into(),
            Self::Move => "Move to".into(),
            Self::Toggle => "Toggle View and Edit".into(),
            Self::Display => "Display options".into(),
            Self::Shortcuts => "Keyboard shortcuts".into(),
            Self::Add => "Add albums".into(),
        }
    }
    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::Add => "C",
            Self::Sidebar => "[",
            Self::Create(true) => "Shift+N",
            Self::Create(false) => "N",
            Self::Rename => "F2",
            Self::Move => "M",
            Self::Toggle => "E",
            Self::Display => "V",
            Self::Shortcuts => "?",
            _ => "",
        }
    }
}
pub fn path(catalog: &Catalog, id: &str) -> String {
    let value = catalog
        .path(id)
        .into_iter()
        .skip(1)
        .map(|i| i.name.as_str())
        .collect::<Vec<_>>()
        .join(" › ");
    if value.is_empty() {
        "Collection".into()
    } else {
        value
    }
}
pub fn album_place(
    copy: &CollectionSnapshot,
    catalog: &Catalog,
    id: &str,
) -> Option<(String, String)> {
    let rows = copy.memberships(id).ok()?;
    let mut places = rows
        .iter()
        .filter_map(|row| {
            let id = row["listId"].as_str()?;
            catalog.items.get(id)?;
            let name = path(catalog, id);
            Some((search_key(&name), id, name))
        })
        .collect::<Vec<_>>();
    sort_paths(&mut places);
    let Some((_, first, label)) = places.first() else {
        return Some(("unsorted".into(), "Unsorted".into()));
    };
    let others = places.len() - 1;
    Some((
        (*first).to_owned(),
        if others > 0 {
            format!("{label} +{others} more")
        } else {
            label.clone()
        },
    ))
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedResult {
    pub route: String,
    pub album: Option<String>,
    pub title: String,
    pub sub: String,
    pub place: String,
}
impl SharedResult {
    fn container(
        root: &str,
        id: &str,
        title: String,
        kind: &str,
        owner: Option<&str>,
        path: &[String],
    ) -> Self {
        let owner = owner.unwrap_or("a collector");
        let mut place = format!("Shared by {owner}");
        if !path.is_empty() {
            place.push_str(" · ");
            place.push_str(&path.join(" › "));
        }
        Self {
            route: format!("shared/{root}/{id}"),
            album: None,
            title,
            sub: kind.to_owned(),
            place,
        }
    }
}
pub fn shared_query(text: &str) -> String {
    let units = text.encode_utf16().take(SEARCH_LENGTH).collect::<Vec<_>>();
    String::from_utf16_lossy(&units)
}
pub async fn shared(api: &Client, query: &str) -> anyhow::Result<Vec<SharedResult>> {
    let params = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("scope", "shared")
        .append_pair("limit", &SEARCH_LIMIT.to_string())
        .append_pair("q", query)
        .finish();
    let data = backend::read::<SearchResults>(api, &format!("/v1/search?{params}"))
        .await?
        .shared;
    let mut hits = vec![];
    for f in data.folders.items {
        hits.push(SharedResult::container(
            &f.root_id,
            &f.id,
            f.name,
            "Folder",
            f.owner.display_name.as_deref(),
            &f.location,
        ));
    }
    for l in data.lists.items {
        hits.push(SharedResult::container(
            &l.root_id,
            &l.id,
            l.name,
            "List",
            l.owner.display_name.as_deref(),
            &l.location,
        ));
    }
    for a in data.albums.items {
        if let Some(first) = a.lists.first() {
            let mut row = SharedResult::container(
                &first.root_id,
                &first.id,
                a.title,
                &a.artist_credit,
                a.owner.display_name.as_deref(),
                &first.location,
            );
            row.album = Some(a.id);
            hits.push(row);
        }
    }
    Ok(hits)
}
pub fn demo(data: &SharedSnapshot, q: &str) -> Vec<SharedResult> {
    let owner = data.owner.display_name.as_deref().unwrap_or("a collector");
    let place = format!("Shared by {owner}");
    let root = &data.root_id;
    let mut hits = data
        .containers
        .iter()
        .filter(|c| matches(q, &c.name))
        .map(|c| SharedResult {
            route: format!("shared/{root}/{}", c.id),
            album: None,
            title: c.name.clone(),
            sub: if c.kind.as_str() == "folder" {
                "Folder"
            } else {
                "List"
            }
            .into(),
            place: place.clone(),
        })
        .collect::<Vec<_>>();
    hits.extend(
        data.albums
            .iter()
            .filter(|a| matches(q, &a.title) || matches(q, &a.artist_credit))
            .filter_map(|a| {
                let list = &data
                    .memberships
                    .iter()
                    .find(|m| m.album_id == a.id)?
                    .list_id;
                Some(SharedResult {
                    route: format!("shared/{root}/{list}"),
                    album: Some(a.id.clone()),
                    title: a.title.clone(),
                    sub: a.artist_credit.clone(),
                    place: place.clone(),
                })
            }),
    );
    hits
}
