//! A complete, immutable view read on a worker from a single snapshot.
use crate::{navigation::Item, startup::Library};
use anyhow::{Context as _, Result};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use tonaris_sync::core::{
    ids::Ids,
    links, order, position,
    wire::{Album, Link, Membership, Mutation, Position, Service, SortDir, SortMode},
};

pub(super) fn raw(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

pub(super) fn edit(name: &str, args: Value, base: Value) -> Option<Mutation> {
    let id = Ids::default().generate().ok()?;
    let mut envelope = json!({"name":name,"mutationId":id.to_string()});
    envelope["args"] = args;
    envelope["base"] = base;
    serde_json::from_value(envelope).ok()
}
pub(super) fn patch(view: Option<&str>, from: &Value, mut changes: Value) -> Option<Mutation> {
    let mut base = json!({});
    let fields = changes.as_object_mut()?;
    fields.retain(|key, value| *value != from[key]);
    // The pair is one setting, even when only one half changed (FR-09.4).
    for pair in [["sortMode", "sortDir"], ["layout", "gatefold"]] {
        if pair.iter().any(|key| fields.contains_key(*key)) {
            for key in pair {
                fields.entry(key).or_insert_with(|| from[key].clone());
            }
        }
    }
    for key in fields.keys() {
        base[key] = from[key].clone();
    }
    if fields.is_empty() {
        return None;
    }
    if let Some(key) = view {
        changes["viewKey"] = key.into();
        edit("view.set", changes, base)
    } else {
        edit("defaults.set", changes, base)
    }
}

pub(super) struct Page {
    pub route: String,
    pub shared_fields: Option<super::fields::Definitions>,
    pub saved: Value,
    pub defaults: Value,
    pub sort: SortMode,
    pub dir: SortDir,
    pub layout: String,
    pub grouped: bool,
    pub gatefold: bool,
    pub description: String,
    pub candidates: Vec<String>,
    pub albums: HashMap<String, Album>,
    pub links: HashMap<String, Vec<Link>>,
    pub sequence: Vec<String>,
    pub order: Vec<String>,
    unfolded: Vec<String>,
    pub sections: Vec<(&'static str, std::ops::Range<usize>)>,
    pub counts: HashMap<&'static str, usize>,
    pub keys: order::Keys,
    pub stats: super::inspector::Stats,
    pub years: Option<(u64, u64)>,
}

fn records(data: &Library, item: &Item) -> Result<Vec<Album>> {
    let copy = &data.copy;
    if item.folder()
        && item.kind.is_some()
        && (!item.id.starts_with("shared/") || data.shared(&item.id).is_some())
    {
        let copy = data.shared(&item.id).unwrap_or(copy);
        let mut result = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![raw(&item.id).to_owned()];
        while let Some(folder) = stack.pop() {
            if !seen.insert(folder.clone()) {
                continue;
            }
            for child in &*copy.group("container", &folder)? {
                let id = child["id"].as_str().context("missing child")?;
                if child["kind"] == "folder" {
                    stack.push(id.to_owned());
                    continue;
                }
                result.extend(
                    entries_for(copy, id)?
                        .into_iter()
                        .filter(|a| seen.insert(a.id.clone())),
                );
            }
        }
        return Ok(result);
    }
    if !item.albums() {
        return Ok(vec![]);
    }
    if item.id == "unsorted" {
        let rows = copy
            .unsorted()?
            .iter()
            .map(Album::deserialize)
            .collect::<Result<Vec<_>, _>>()?;
        let mut sorted: Vec<_> = rows.iter().collect();
        order::unsorted(&mut sorted);
        return Ok(sorted.into_iter().cloned().collect());
    }
    let id = raw(&item.id);
    if item.id.starts_with("shared/") {
        if let Some(copy) = data.shared(&item.id) {
            return entries_for(copy, id);
        }
        let Some(share) = data.demo.as_ref() else {
            return Ok(vec![]);
        };
        let mut entries: Vec<_> = share
            .memberships
            .iter()
            .filter(|m| m.list_id == id)
            .collect();
        order::entries(&mut entries);
        return Ok(entries
            .iter()
            .filter_map(|m| share.albums.iter().find(|a| a.id == m.album_id).cloned())
            .collect());
    }
    entries_for(copy, id)
}
fn entries_for(copy: &tonaris_sync::CollectionSnapshot, id: &str) -> Result<Vec<Album>> {
    let entries = copy
        .group("membership", id)?
        .iter()
        .map(Membership::deserialize)
        .collect::<Result<Vec<_>, _>>()?;
    let mut sorted: Vec<_> = entries.iter().collect();
    order::entries(&mut sorted);
    sorted
        .into_iter()
        .map(|m| copy.record("album", &m.album_id)?.context("missing album"))
        .collect()
}

impl Page {
    fn links(
        data: &Library,
        item: &Item,
        records: &[Album],
        defaults: &Value,
    ) -> Result<HashMap<String, Vec<Link>>> {
        let list = item.albums();
        let copy = &data.copy;
        let pref: Vec<Service> =
            serde_json::from_value(defaults["serviceOrder"].clone()).unwrap_or_default();
        let services = links::services_in_order(&pref);
        let mut links = HashMap::new();
        for a in records.iter().filter(|_| list) {
            let mut saved = if let Some(shared) = &data.demo
                && item.id.starts_with("shared/")
            {
                shared
                    .links
                    .iter()
                    .filter(|l| l.album_id == a.id)
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                data.shared(&item.id)
                    .unwrap_or(copy)
                    .group("link", &a.id)?
                    .iter()
                    .map(Link::deserialize)
                    .collect::<Result<Vec<_>, _>>()?
            };
            if !saved.is_empty() {
                saved.sort_by_key(|l| {
                    services
                        .iter()
                        .position(|s| **s == l.service)
                        .unwrap_or(usize::MAX)
                });
                links.insert(a.id.clone(), saved);
            }
        }

        Ok(links)
    }
    fn sorting(saved: &Value, defaults: &Value, list: bool) -> (SortMode, SortDir) {
        let chosen = matches!(saved["sortMode"].as_str(), Some("name" | "manual"))
            || saved["sortMode"] == if list { "year" } else { "created" };
        let pick = |key: &str, fallback: &str| {
            if chosen && !saved[key].is_null() {
                saved[key].clone()
            } else {
                defaults[fallback].clone()
            }
        };
        let sort = SortMode::from(
            pick(
                "sortMode",
                if list {
                    "listSortMode"
                } else {
                    "folderSortMode"
                },
            )
            .as_str()
            .unwrap_or(if list { "year" } else { "manual" })
            .to_owned(),
        );
        let dir = SortDir::from(
            pick(
                "sortDir",
                if list { "listSortDir" } else { "folderSortDir" },
            )
            .as_str()
            .unwrap_or("asc")
            .to_owned(),
        );
        (sort, dir)
    }
    pub fn read(data: &Library, item: &Item) -> Result<Self> {
        let id = raw(&item.id);
        let list = item.albums();
        let copy = &data.copy;
        let saved: Value = copy.record("view", id)?.unwrap_or_default();
        let mut defaults = copy
            .all("defaults")?
            .first()
            .cloned()
            .unwrap_or_else(|| json!({}));
        if defaults["gatefold"].is_null() {
            defaults["gatefold"] = false.into();
        }
        let keys = copy
            .group("position", id)?
            .iter()
            .map(Position::deserialize)
            .map(|p| p.map(|p| (p.item_id, p.key)))
            .collect::<Result<order::Keys, _>>()?;
        let (sort, dir) = Self::sorting(&saved, &defaults, list);
        let layout = saved["layout"]
            .as_str()
            .or_else(|| defaults[if list { "layout" } else { "folderLayout" }].as_str())
            .unwrap_or(if list { "rows" } else { "grid" })
            .to_owned();
        let grouped = list
            && saved["grouped"]
                .as_bool()
                .unwrap_or_else(|| defaults["grouped"] == true);
        let gatefold = list
            && saved["gatefold"]
                .as_bool()
                .unwrap_or_else(|| saved["layout"].is_null() && defaults["gatefold"] == true);
        let records = records(data, item)?;
        let candidates = records
            .iter()
            .filter(|a| a.artwork_url.is_some())
            .map(|a| a.id.clone())
            .collect();
        let mut sorted: Vec<_> = records.iter().filter(|_| list).collect();
        order::albums(&mut sorted, &sort, &dir, &keys);
        let sequence = if list {
            sorted.iter().map(|a| a.id.clone()).collect()
        } else {
            item.children.iter().map(|id| raw(id).to_owned()).collect()
        };
        let mut order = vec![];
        let mut sections = vec![];
        if grouped {
            for (group, rows) in order::sections(&sorted) {
                let start = order.len();
                order.extend(rows.iter().map(|a| a.id.clone()));
                sections.push((group, start..order.len()));
            }
        } else {
            order.clone_from(if list { &sequence } else { &item.children });
            sections.push(("", 0..order.len()));
        }
        let links = Self::links(data, item, &records, &defaults)?;
        let years = records
            .iter()
            .filter_map(|a| a.recording_year_start.or(a.original_year));
        let years = years.clone().min().zip(years.max());
        let albums = records.into_iter().map(|a| (a.id.clone(), a)).collect();
        let mut page = Self {
            stats: super::inspector::Stats::default(),
            candidates,
            route: item.id.clone(),
            shared_fields: data
                .shared(&item.id)
                .filter(|s| s.access == tonaris_sync::Access::Edit)
                .map(|s| super::fields::Definitions::read(s, false, &s.saves()?))
                .transpose()?,
            description: item.description.clone(),
            saved,
            defaults,
            sort,
            dir,
            layout,
            grouped,
            gatefold,
            keys,
            sequence,
            unfolded: vec![],
            order,
            counts: sections.iter().map(|(key, r)| (*key, r.len())).collect(),
            sections,
            albums,
            links,
            years,
        };
        page.stats = super::inspector::Stats::read(&page);
        Ok(page)
    }
    pub fn collapse(&mut self, hidden: &std::collections::HashSet<&'static str>) {
        if !self.grouped || hidden.is_empty() {
            return;
        }
        let mut visible = vec![];
        for (name, span) in &mut self.sections {
            let start = visible.len();
            if !hidden.contains(name) {
                visible.extend_from_slice(&self.order[span.clone()]);
            }
            *span = start..visible.len();
        }
        self.unfolded = std::mem::replace(&mut self.order, visible);
    }
    pub fn all(&self) -> &[String] {
        if self.unfolded.is_empty() {
            &self.order
        } else {
            &self.unfolded
        }
    }
    pub fn header(&self, choices: &Value) -> Option<&Album> {
        choices["headerAlbumId"]
            .as_str()
            .and_then(|id| self.albums.get(id))
            .filter(|a| a.artwork_url.is_some())
            .or_else(|| self.candidates.first().and_then(|id| self.albums.get(id)))
    }
    pub fn update(&self, changes: Value) -> Option<Mutation> {
        patch(Some(raw(&self.route)), &self.saved, changes)
    }
    pub fn group(&self, index: usize) -> Option<std::ops::Range<usize>> {
        self.sections
            .iter()
            .find(|(_, span)| span.contains(&index))
            .map(|(_, span)| span.clone())
    }
    pub fn move_item(&self, from: usize, to: usize, after: bool) -> Option<Mutation> {
        if self.route == "shared"
            || self.sort != SortMode::Manual
            || !self.group(from)?.contains(&to)
            || from == to
        {
            return None;
        }
        let item = raw(self.order.get(from)?);
        let neighbor = raw(self.order.get(to)?);
        let writes = position::plan_move(&self.sequence, &self.keys, item, neighbor, after)?;
        let mut base = json!({});
        for id in writes.keys() {
            base[id] = json!(self.keys.get(id));
        }
        edit(
            "order.set",
            json!({"viewKey":raw(&self.route),"keys":writes}),
            base,
        )
    }
}
