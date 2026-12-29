//! The local index returns IDs. Only visible results need titles, artwork and paths.
use crate::{backend, navigation::Catalog};
use serde::Deserialize;
use std::collections::HashSet;
use tonaris_sync::{
    Client, CollectionSnapshot,
    core::{
        normalize::{matches, search_key},
        search::sort_paths,
        wire::SharedSnapshot,
    },
};

pub const PREVIEW: usize = 8;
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
            Self::Toggle => "Toggle View and Edit".into(),
            Self::Display => "Display options".into(),
            Self::Shortcuts => "Keyboard shortcuts".into(),
            Self::Add => "Add albums".into(),
        }
    }
    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::Add => "C",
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
#[derive(Deserialize)]
struct Response {
    shared: Shared,
}
#[derive(Deserialize)]
struct Shared {
    folders: Hits,
    lists: Hits,
    albums: Hits,
}
#[derive(Deserialize)]
struct Hits {
    items: Vec<Hit>,
}
#[derive(Deserialize)]
struct Owner {
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hit {
    id: String,
    owner: Owner,
    name: Option<String>,
    root_id: Option<String>,
    location: Option<Vec<String>>,
    title: Option<String>,
    artist_credit: Option<String>,
    lists: Option<Vec<Place>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    id: String,
    root_id: String,
    location: Vec<String>,
}
impl Hit {
    fn result(self) -> Option<SharedResult> {
        let owner = self
            .owner
            .display_name
            .unwrap_or_else(|| "a collector".into());
        let (place, title, album) = if let Some(title) = self.title {
            (self.lists?.into_iter().next()?, title, Some(self.id))
        } else {
            (
                Place {
                    id: self.id,
                    root_id: self.root_id?,
                    location: self.location?,
                },
                self.name?,
                None,
            )
        };
        let mut by = format!("Shared by {owner}");
        if !place.location.is_empty() {
            by.push_str(" · ");
            by.push_str(&place.location.join(" › "));
        }
        Some(SharedResult {
            route: format!("shared/{}/{}", place.root_id, place.id),
            album,
            title,
            sub: self.artist_credit.unwrap_or_default(),
            place: by,
        })
    }
}
pub async fn shared(api: &Client, query: &str) -> anyhow::Result<Vec<SharedResult>> {
    let params = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("scope", "shared")
        .append_pair("limit", "100")
        .append_pair("q", query)
        .finish();
    let data = backend::read::<Response>(api, &format!("/v1/search?{params}"))
        .await?
        .shared;
    Ok(data
        .folders
        .items
        .into_iter()
        .chain(data.lists.items)
        .chain(data.albums.items)
        .filter_map(Hit::result)
        .collect())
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
            sub: String::new(),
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
