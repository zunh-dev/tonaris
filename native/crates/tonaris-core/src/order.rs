//! Personal ordering. The input to manual album order is the list's entry order.
use crate::{
    normalize::{compare, search_key},
    wire::{Album, Container, ContainerKind, Membership, ReleaseType, SortDir, SortMode},
};
use std::{cmp::Ordering, collections::HashMap};

pub type Keys = HashMap<String, String>;
fn arranged(a: &str, b: &str, keys: &Keys) -> Ordering {
    match (keys.get(a), keys.get(b)) {
        (Some(x), Some(y)) => x.cmp(y).then_with(|| a.cmp(b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

fn direction(order: Ordering, dir: &SortDir) -> Ordering {
    if *dir == SortDir::Desc {
        order.reverse()
    } else {
        order
    }
}

pub fn entries(rows: &mut [&Membership]) {
    rows.sort_by(|a, b| {
        a.added_at
            .cmp(&b.added_at)
            .then_with(|| a.album_id.cmp(&b.album_id))
    });
}
pub fn unsorted(rows: &mut [&Album]) {
    rows.sort_by(|a, b| b.id.cmp(&a.id));
}

pub fn albums(rows: &mut [&Album], mode: &SortMode, dir: &SortDir, keys: &Keys) {
    if *mode == SortMode::Manual {
        rows.sort_by(|a, b| arranged(&a.id, &b.id, keys));
        return;
    }
    let names: HashMap<_, _> = rows
        .iter()
        .map(|a| {
            (
                a.id.as_str(),
                (search_key(&a.title), search_key(&a.artist_credit)),
            )
        })
        .collect();
    rows.sort_by(|a, b| {
        let (ta, aa) = &names[a.id.as_str()];
        let (tb, ab) = &names[b.id.as_str()];
        let title = compare(ta, tb);
        let order = if *mode == SortMode::Year {
            let ya = a.recording_year_start.or(a.original_year);
            let yb = b.recording_year_start.or(b.original_year);
            let by_year = match (ya, yb) {
                (Some(x), Some(y)) => direction(x.cmp(&y), dir),
                _ => ya.is_none().cmp(&yb.is_none()),
            };
            by_year.then(title)
        } else {
            direction(title, dir).then_with(|| compare(aa, ab))
        };
        order.then_with(|| a.id.cmp(&b.id))
    });
}
pub fn containers(rows: &mut [&Container], mode: &SortMode, dir: &SortDir, keys: &Keys) {
    if *mode == SortMode::Manual {
        rows.sort_by(|a, b| arranged(&a.id, &b.id, keys).then_with(|| a.id.cmp(&b.id)));
        return;
    }
    let names: HashMap<_, _> = rows
        .iter()
        .map(|c| (c.id.as_str(), search_key(&c.name)))
        .collect();
    rows.sort_by(|a, b| {
        let kind = (a.kind != ContainerKind::Folder).cmp(&(b.kind != ContainerKind::Folder));
        kind.then_with(|| {
            if *mode == SortMode::Name {
                direction(compare(&names[a.id.as_str()], &names[b.id.as_str()]), dir)
                    .then_with(|| a.id.cmp(&b.id))
            } else {
                direction(a.id.cmp(&b.id), dir)
            }
        })
    });
}
const GROUPS: [&str; 6] = [
    "album",
    "ep",
    "single",
    "live",
    "compilation",
    "unclassified",
];
pub fn group(album: &Album) -> &'static str {
    if album.is_live == Some(true) {
        return "live";
    }
    match &album.release_type {
        Some(ReleaseType::Album) => "album",
        Some(ReleaseType::Ep) => "ep",
        Some(ReleaseType::Single) => "single",
        Some(ReleaseType::Compilation) => "compilation",
        _ => "unclassified",
    }
}
pub fn sections<'a>(rows: &[&'a Album]) -> Vec<(&'static str, Vec<&'a Album>)> {
    GROUPS
        .into_iter()
        .filter_map(|name| {
            let section: Vec<_> = rows.iter().copied().filter(|a| group(a) == name).collect();
            (!section.is_empty()).then_some((name, section))
        })
        .collect()
}
