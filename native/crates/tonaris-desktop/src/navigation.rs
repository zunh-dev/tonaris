//! Locations keep identity across renames. Shared IDs are scoped to the authorized root.
use crate::style;
use anyhow::Result;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
pub use tonaris_sync::core::tree::SharingBadge;
use tonaris_sync::{
    CollectionSnapshot, Device, Stage,
    core::{
        normalize::SearchText,
        order,
        tree::{Tree, glyph},
        wire::{
            Container, ContainerKind, Position, Shared, SharedSnapshot, SortDir, SortMode,
            TrashUnitKind, View,
        },
    },
};

#[derive(Default, Debug)]
pub struct Inbox {
    pub shared: Option<Shared>,
    pub sharing: Option<tonaris_sync::core::wire::Audience>,
    pub invitations: usize,
    pub approvals: Option<tonaris_sync::core::wire::Approvals>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub sharing: Option<SharingBadge>,
    pub id: String,
    pub name: String,
    pub search: SearchText,
    pub description: String,
    pub owner: Option<String>,
    pub icon: String,
    pub color: u32,
    pub count: Option<usize>,
    pub parent: Option<String>,
    pub children: Vec<String>,
    pub kind: Option<ContainerKind>,
}
impl Item {
    fn new(id: &str, name: &str, icon: &str, count: Option<usize>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            search: SearchText::new(name),
            description: String::new(),
            owner: None,
            sharing: None,
            icon: icon.into(),
            color: style::FG_SECONDARY,
            count,
            parent: None,
            children: vec![],
            kind: None,
        }
    }
    pub fn folder(&self) -> bool {
        self.kind == Some(ContainerKind::Folder) || self.id == "shared"
    }
    pub fn albums(&self) -> bool {
        self.kind == Some(ContainerKind::List) || self.id == "unsorted"
    }
    pub fn accessible_name(&self) -> String {
        let mut name = self.label();
        if let Some(badge) = self.sharing {
            name.push_str(", ");
            name.push_str(badge.label());
        }
        if let Some(owner) = &self.owner {
            name.push_str(", shared by ");
            name.push_str(owner);
        }
        if let Some(n) = self.count {
            name.push_str(", ");
            name.push_str(&n.to_string());
            if self.albums() {
                name.push_str(if n == 1 { " album" } else { " albums" });
            }
        }
        name
    }
    pub fn label(&self) -> String {
        match self.kind {
            Some(ContainerKind::Folder) => format!("Folder, {}", self.name),
            Some(ContainerKind::List) => format!("List, {}", self.name),
            _ => self.name.clone(),
        }
    }
}

#[derive(Default)]
struct Arrangement {
    views: HashMap<String, View>,
    keys: HashMap<String, order::Keys>,
    defaults: serde_json::Value,
}
impl Arrangement {
    fn read(copy: &CollectionSnapshot) -> Result<Self> {
        let mut a = Self {
            defaults: copy.all("defaults")?.first().cloned().unwrap_or_default(),
            ..Self::default()
        };
        for raw in &*copy.all("view")? {
            let view = View::deserialize(raw)?;
            a.views.insert(view.view_key.clone(), view);
        }
        for raw in &*copy.all("position")? {
            let position = Position::deserialize(raw)?;
            a.keys
                .entry(position.view_key)
                .or_default()
                .insert(position.item_id, position.key);
        }
        Ok(a)
    }
    fn sort(&self, key: &str, rows: &mut [&Container]) {
        if rows.len() < 2 {
            return;
        }
        let view = self.views.get(key);
        let mode = view.and_then(|v| v.sort_mode.clone()).unwrap_or_else(|| {
            SortMode::from(
                self.defaults["folderSortMode"]
                    .as_str()
                    .unwrap_or("manual")
                    .to_owned(),
            )
        });
        let dir = view.and_then(|v| v.sort_dir.clone()).unwrap_or_else(|| {
            SortDir::from(
                self.defaults["folderSortDir"]
                    .as_str()
                    .unwrap_or("asc")
                    .to_owned(),
            )
        });
        let empty = order::Keys::default();
        order::containers(rows, &mode, &dir, self.keys.get(key).unwrap_or(&empty));
    }
}

#[derive(Default, Debug)]
pub struct Catalog {
    pub items: HashMap<String, Item>,
    pub conflicts: usize,
    active: Option<(String, Box<Self>)>,
    pub owned: Vec<Container>,
    pub trash: Vec<tonaris_sync::core::wire::TrashUnit>,
    pub trash_search: Vec<SearchText>,
    pub trash_folders: HashMap<String, String>,
}
impl Catalog {
    pub fn index_trash(&mut self) {
        self.trash_search.clear();
        self.trash_search.reserve(self.trash.len());
        self.trash_folders.clear();
        for unit in &self.trash {
            self.trash_search.push(SearchText::new(&unit.name));
            if unit.kind == TrashUnitKind::Folder {
                self.trash_folders
                    .insert(unit.root_id.clone(), unit.name.clone());
                self.trash_folders
                    .extend(unit.members.iter().map(|m| (m.id.clone(), m.name.clone())));
            }
        }
    }
    pub fn read(
        copy: &CollectionSnapshot,
        inbox: &Inbox,
        demo: Option<&SharedSnapshot>,
        creator: bool,
    ) -> Result<Self> {
        let count = usize::try_from(copy.album_count()?)?;
        let mut result = Self::default();
        result.trash = copy
            .all("trashUnit")?
            .iter()
            .map(tonaris_sync::core::wire::TrashUnit::deserialize)
            .collect::<std::result::Result<_, _>>()?;
        result.trash.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
        result.index_trash();
        for (id, name, icon, badge) in [
            ("root", "Collection", "Library", Some(count)),
            (
                "unsorted",
                "Unsorted",
                "Inbox",
                Some(copy.unsorted()?.len()),
            ),
            ("trash", "Trash", "Trash2", Some(result.trash.len())),
            ("shared", "Shared with me", "Users", None),
            ("people", "People", "Contact", None),
            (
                "invitations",
                "Invitations",
                "MailOpen",
                Some(inbox.invitations),
            ),
            (
                "approvals",
                "Pending approvals",
                "ShieldCheck",
                Some(inbox.approvals.as_ref().map_or(0, |q| q.approvals.len())),
            ),
            ("history", "History", "History", None),
            ("map", "Collection map", "Orbit", None),
            ("settings", "Settings", "Settings", None),
            ("activity", "Activity", "Activity", None),
            ("admin", "Creator Admin", "Shield", None),
        ] {
            if id != "admin" || creator {
                result.items.insert(
                    id.into(),
                    Item::new(id, name, icon, badge.filter(|v| *v != 0)),
                );
            }
        }
        result.conflicts = copy
            .saves()?
            .iter()
            .filter(|s| s.stage == Stage::Conflict)
            .count();
        let arrange = Arrangement::read(copy)?;
        let rows = copy
            .all("container")?
            .iter()
            .map(Container::deserialize)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        result.add(&rows, None, &arrange, &copy.list_counts()?);
        result.owned = rows;
        if let Some(own) = &inbox.sharing {
            result.sharing_badges(own);
        }
        if let Some(shared) = demo {
            let mut counts = HashMap::new();
            for entry in &shared.memberships {
                *counts.entry(entry.list_id.clone()).or_default() += 1;
            }
            result.add(&shared.containers, Some(&shared.root_id), &arrange, &counts);
            result.owner(&shared.root_id, shared.owner.display_name.as_ref());
        }
        if let Some(index) = &inbox.shared {
            let references = copy.all("reference")?;
            let active = references
                .iter()
                .filter_map(|row| row["containerId"].as_str())
                .collect::<HashSet<_>>();
            result.add_shared(index, &active, &arrange);
        }
        Ok(result)
    }
    pub fn scope(&self, route: &str) -> &Self {
        self.for_share(crate::active_share::root(route))
    }
    pub fn for_share(&self, root: Option<&str>) -> &Self {
        static EMPTY: std::sync::LazyLock<Catalog> = std::sync::LazyLock::new(Catalog::default);
        let Some(root) = root else {
            return self;
        };
        self.active
            .as_ref()
            .filter(|(key, _)| key == root)
            .map_or(&EMPTY, |(_, catalog)| catalog.as_ref())
    }
    pub fn active_share(&mut self, data: &crate::startup::Library) -> Result<()> {
        let Some(share) = &data.share else {
            return Ok(());
        };
        let root = &share.root;
        let key = format!("shared/{root}/{root}");
        if !self.items.contains_key(&key) {
            return Ok(());
        }
        if !share.readable() && share.copy.access != tonaris_sync::Access::Lost {
            return Ok(());
        }
        let owner = self.items.get(&key).and_then(|item| item.owner.clone());
        let index = self.items.get_mut("shared").and_then(|top| {
            let index = top.children.iter().position(|k| k == &key)?;
            top.children.remove(index);
            Some(index)
        });
        self.items
            .retain(|route, _| crate::active_share::root(route) != Some(root));
        if !share.readable() {
            return Ok(());
        }
        let arrange = Arrangement::read(&data.copy)?;
        let counts = share.copy.list_counts()?;
        let mut rows = share
            .copy
            .all("container")?
            .iter()
            .map(Container::deserialize)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for c in &mut rows {
            if c.id == *root {
                c.parent_id = None;
            }
        }
        self.add(&rows, Some(root), &arrange, &counts);
        self.owner(root, owner.as_ref());
        if let Some(top) = self.items.get_mut("shared")
            && let Some(i) = index
            && top.children.last() == Some(&key)
        {
            top.children.pop();
            top.children.insert(i, key);
        }
        let mut scoped = Self::default();
        scoped.add(&rows, None, &arrange, &counts);
        scoped.owned = rows;
        self.active = Some((root.clone(), Box::new(scoped)));
        Ok(())
    }
    fn owner(&mut self, root: &str, owner: Option<&String>) {
        if let Some(item) = self.items.get_mut(&format!("shared/{root}/{root}")) {
            item.owner = owner.cloned();
        }
    }
    fn add_shared(&mut self, index: &Shared, active: &HashSet<&str>, arrange: &Arrangement) {
        for entry in index
            .entries
            .iter()
            .filter(|e| e.available && active.contains(e.container_id.as_str()))
        {
            let (Some(kind), Some(name)) = (&entry.kind, &entry.name) else {
                continue;
            };
            // The index puts the root beside its descendants. A shared list has no descendants.
            let mut rows = vec![Container {
                id: entry.container_id.clone(),
                name: name.clone(),
                kind: kind.clone(),
                parent_id: None,
                icon: entry.icon.clone(),
                color: entry.color.clone(),
                description: None,
                extra: std::collections::BTreeMap::new(),
            }];
            rows.extend(entry.containers.iter().map(|c| Container {
                id: c.id.clone(),
                kind: c.kind.clone(),
                name: c.name.clone(),
                parent_id: c.parent_id.clone(),
                description: None,
                icon: c.icon.clone(),
                color: c.color.clone(),
                extra: std::collections::BTreeMap::new(),
            }));
            self.add(&rows, Some(&entry.container_id), arrange, &HashMap::new());
            self.owner(&entry.container_id, entry.owner.display_name.as_ref());
        }
    }

    // Delegate sharing inheritance to tonaris-core so web and desktop share one rule.
    fn sharing_badges(&mut self, own: &tonaris_sync::core::wire::Audience) {
        let badges = Tree::new(&self.owned).sharing(own);
        for (id, badge) in badges {
            if let Some(item) = self.items.get_mut(id) {
                item.sharing = Some(badge);
            }
        }
    }

    fn add(
        &mut self,
        rows: &[Container],
        share: Option<&str>,
        arrange: &Arrangement,
        counts: &HashMap<String, usize>,
    ) {
        let tree = Tree::new(rows);
        let key =
            |id: &str| share.map_or_else(|| id.to_owned(), |root| format!("shared/{root}/{id}"));
        let top = if share.is_some() { "shared" } else { "root" };
        let mut stack = vec![(None, top.to_owned(), None)];
        while let Some((parent, location, color)) = stack.pop() {
            let mut children = tree.children(parent).to_vec();
            arrange.sort(parent.unwrap_or("root"), &mut children);
            let mut ids = Vec::with_capacity(children.len());
            for row in children {
                let id = key(&row.id);
                if self.items.contains_key(&id) {
                    continue;
                }
                let mut item = Item::new(&id, &row.name, glyph(row), counts.get(&row.id).copied());
                item.parent = Some(location.clone());
                item.kind = Some(row.kind.clone());
                item.description = row.description.clone().unwrap_or_default();
                let inherited = row.color.as_ref().or(color);
                item.color = style::folder(inherited);
                if item.folder() {
                    stack.push((Some(&row.id), id.clone(), inherited));
                }
                ids.push(id.clone());
                self.items.insert(id, item);
            }
            if let Some(node) = self.items.get_mut(&location) {
                node.children.extend(ids);
            }
        }
    }

    pub fn path(&self, id: &str) -> Vec<&Item> {
        let mut path = vec![];
        let mut next = self.items.get(id);
        while let Some(item) = next {
            path.push(item);
            next = item.parent.as_ref().and_then(|p| self.items.get(p));
        }
        path.reverse();
        path
    }

    pub fn visible(&self, expanded: &HashSet<String>) -> Vec<Row> {
        let mut rows = vec![];
        let mut visit = |id: &str| {
            if id.starts_with(':') {
                rows.push(Row {
                    id: id.into(),
                    level: 0,
                });
                return;
            }
            let mut stack = vec![(id.to_owned(), 0usize)];
            while let Some((id, level)) = stack.pop() {
                let Some(item) = self.items.get(&id) else {
                    continue;
                };
                if expanded.contains(&id) {
                    stack.extend(
                        item.children
                            .iter()
                            .rev()
                            .map(|child| (child.clone(), level + 1)),
                    );
                }
                rows.push(Row { id, level });
            }
        };
        for id in ["root", "unsorted", "trash"] {
            visit(id);
        }
        if let Some(root) = self.items.get("root") {
            if !root.children.is_empty() {
                visit(":Folders");
            }
            for id in &root.children {
                visit(id);
            }
        }
        for id in [
            ":Sharing",
            "shared",
            "people",
            "invitations",
            "approvals",
            ":Workspace",
            "history",
            "map",
            "admin",
        ] {
            visit(id);
        }
        rows
    }
}
#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub level: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}
impl Camera {
    pub const HOME: Self = Self {
        x: 0.,
        y: 0.,
        zoom: 1.,
    };
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.x = (self.x - dx / self.zoom).clamp(-1., 1.);
        self.y = (self.y - dy / self.zoom).clamp(-1., 1.);
    }
    pub fn scale(&mut self, factor: f32, x: f32, y: f32) {
        let zoom = (self.zoom * factor).clamp(1., 8192.);
        let delta = 1. / self.zoom - 1. / zoom;
        self.x = x.mul_add(delta, self.x).clamp(-1., 1.);
        self.y = y.mul_add(delta, self.y).clamp(-1., 1.);
        self.zoom = zoom;
    }
}
#[derive(Clone, Debug)]
pub struct Place {
    pub folder: Option<String>,
    pub camera: Camera,
    pub id: String,
    pub selection: Option<String>,
    pub panel: bool,
    pub panel_hidden: bool,
    pub standalone: bool,
    pub scroll: f32,
}
impl Place {
    const fn new(id: String, panel_hidden: bool) -> Self {
        Self {
            id,
            selection: None,
            folder: None,
            camera: Camera::HOME,
            panel: false,
            panel_hidden,
            standalone: false,
            scroll: 0.,
        }
    }
}
pub struct Navigation {
    pub current: Place,
    pub expanded: HashSet<String>,
    pub back: Vec<Place>,
    pub forward: Vec<Place>,
}
impl Navigation {
    pub fn restore(device: &Device, catalog: &Catalog) -> Self {
        let id = device
            .last_view
            .as_ref()
            .filter(|id| catalog.items.contains_key(*id))
            .cloned()
            .unwrap_or_else(|| "root".into());
        let mut expanded = device.expanded.iter().cloned().collect::<HashSet<_>>();
        if device.last_view.is_none() {
            expanded.insert("shared".into());
        }
        let mut nav = Self {
            current: Place::new(id, device.panel_hidden),
            expanded,
            back: vec![],
            forward: vec![],
        };
        if Some(&nav.current.id) == device.last_view.as_ref() {
            nav.current.selection.clone_from(&device.selected_album);
            nav.current.panel = nav.current.selection.is_some();
            #[allow(clippy::cast_precision_loss)]
            {
                nav.current.scroll = device.scroll_offset.min(0) as f32;
            }
        }
        nav.reveal(catalog);
        nav
    }
    pub fn reconcile(&mut self, catalog: &Catalog) {
        for p in self
            .back
            .iter_mut()
            .chain(&mut self.forward)
            .chain(std::iter::once(&mut self.current))
        {
            if p.folder
                .as_ref()
                .is_some_and(|id| !catalog.items.get(id).is_some_and(Item::folder))
            {
                p.folder = None;
                p.camera = Camera::HOME;
            }
        }
        self.back.retain(|p| catalog.items.contains_key(&p.id));
        self.forward.retain(|p| catalog.items.contains_key(&p.id));
        if !catalog.items.contains_key(&self.current.id) {
            self.current = Place::new("root".into(), self.current.panel_hidden);
        }
    }
    pub fn reveal(&mut self, catalog: &Catalog) {
        for parent in catalog.path(&self.current.id).into_iter().rev().skip(1) {
            if parent.folder() {
                self.expanded.insert(parent.id.clone());
            }
        }
    }
    pub fn map(&mut self, folder: Option<String>, panel_hidden: bool) {
        if self.current.id != "map" || self.current.folder != folder {
            let mut next = Place::new("map".into(), panel_hidden);
            next.folder = folder;
            self.back.push(std::mem::replace(&mut self.current, next));
            self.forward.clear();
        }
    }
    pub fn open(&mut self, id: String, panel_hidden: bool) {
        if id == "map" {
            self.map(None, panel_hidden);
            return;
        }
        if id != self.current.id {
            self.back.push(std::mem::replace(
                &mut self.current,
                Place::new(id, panel_hidden),
            ));
            self.forward.clear();
        }
    }
    pub fn step(&mut self, forward: bool) {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        if let Some(next) = from.pop() {
            to.push(std::mem::replace(&mut self.current, next));
        }
    }
    pub fn fold(&mut self, id: &str) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tonaris_sync::core::wire::{ContainerColor, ContainerIcon};
    #[test]
    fn sharing_uses_direct_access_then_inherits_both_types() -> anyhow::Result<()> {
        let mut catalog = Catalog {
            owned: serde_json::from_value(serde_json::json!([
                {"id":"a","kind":"folder","name":"a","parentId":null,"description":null,"color":null,"icon":null,"position":"a0","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"},
                {"id":"b","kind":"folder","name":"b","parentId":null,"description":null,"color":null,"icon":null,"position":"a1","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"},
                {"id":"c","kind":"folder","name":"c","parentId":"a","description":null,"color":null,"icon":null,"position":"a0","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"},
                {"id":"d","kind":"list","name":"d","parentId":"c","description":null,"color":null,"icon":null,"position":"a0","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"}
            ]))?,
            ..Catalog::default()
        };
        for (id, children) in [
            ("root", vec!["a", "b"]),
            ("a", vec!["c"]),
            ("b", vec![]),
            ("c", vec!["d"]),
            ("d", vec![]),
        ] {
            let mut item = Item::new(id, id, "folder", None);
            item.children = children.into_iter().map(str::to_owned).collect();
            catalog.items.insert(id.into(), item);
        }
        let sharing = serde_json::from_value(serde_json::json!({"shared":[
            {"containerId":"a","people":true,"link":false},
            {"containerId":"c","people":false,"link":true}
        ]}))?;
        catalog.sharing_badges(&sharing);
        assert!(catalog.items["b"].sharing.is_none());
        assert_eq!(
            catalog.items["c"].sharing,
            Some(SharingBadge {
                people: false,
                link: true,
                inherited: false
            })
        );
        assert_eq!(
            catalog.items["d"].sharing,
            Some(SharingBadge {
                people: true,
                link: true,
                inherited: true
            })
        );
        assert!(
            catalog.items["d"]
                .accessible_name()
                .contains("through a folder above")
        );
        Ok(())
    }

    #[test]
    fn large_tree_keeps_both_paths_and_uses_unknown_icon_fallback() {
        let mut catalog = Catalog::default();
        catalog.items.insert(
            "root".into(),
            Item::new("root", "Collection", "Library", None),
        );
        let rows = (0..10000)
            .map(|i| Container {
                id: i.to_string(),
                parent_id: if i == 0 {
                    None
                } else if i < 32 {
                    Some((i - 1).to_string())
                } else {
                    Some((i % 31).to_string())
                },
                name: if matches!(i, 32 | 33) {
                    "Jazz".into()
                } else {
                    i.to_string()
                },
                kind: if i < 31 {
                    ContainerKind::Folder
                } else {
                    ContainerKind::List
                },
                color: (i == 0).then_some(ContainerColor::Blue),
                icon: Some(ContainerIcon::Unknown("future".into())),
                description: None,
                extra: std::collections::BTreeMap::new(),
            })
            .collect::<Vec<_>>();
        catalog.add(&rows, None, &Arrangement::default(), &HashMap::new());
        assert_eq!(catalog.items["31"].icon, "list");
        assert_eq!(catalog.items["1"].icon, "folder");
        assert_eq!(
            catalog.items["31"].color,
            style::folder(Some(&ContainerColor::Blue))
        );
        assert_eq!(catalog.path("31").len(), 33);
        assert_eq!(
            catalog.path("32").last().map(|n| &n.name),
            catalog.path("33").last().map(|n| &n.name)
        );
        assert_ne!(catalog.items["32"].parent, catalog.items["33"].parent);
        let expanded = (0..31).map(|i| i.to_string()).collect::<HashSet<_>>();
        assert_eq!(
            catalog
                .visible(&expanded)
                .iter()
                .filter(|r| !r.id.starts_with(':'))
                .count(),
            10001
        );
        assert_eq!(catalog.visible(&HashSet::new()).len(), 5);
    }
}
