//! Folder and list suggestions from the desktop and web icon guide.
use crate::normalize::{search_key, word};
use crate::tables::{DRAWINGS, GUIDE, SKIPPED, SUGGESTIONS};

#[derive(Debug)]
pub struct Key(pub &'static [&'static str], pub bool);
#[derive(Debug)]
pub struct Entry {
    pub label: &'static str,
    pub shelf: &'static str,
    pub genre: &'static str,
    pub keys: &'static [Key],
    pub icons: &'static [&'static str],
}
#[derive(Debug)]
pub struct Drawing {
    pub label: &'static str,
    pub suits: &'static [&'static str],
    pub icon: &'static str,
    pub name: &'static [&'static str],
    pub words: &'static [&'static str],
}

fn words(text: &str) -> Vec<&str> {
    let all: Vec<_> = text.split(|c| !word(c)).filter(|s| !s.is_empty()).collect();
    let useful: Vec<_> = all
        .iter()
        .copied()
        .filter(|w| !SKIPPED.contains(w))
        .collect();
    if useful.is_empty() { all } else { useful }
}
fn within(a: &[&str], b: &[&str]) -> bool {
    a.iter().all(|w| b.contains(w))
}
fn begins(a: &[&str], b: &[&str]) -> bool {
    a.iter().all(|w| b.iter().any(|key| key.starts_with(w)))
}
fn partial(len: usize) -> usize {
    50 + 6 * len.min(4)
}
fn shorthand(entry: &Entry, input: &[&str]) -> bool {
    !entry.genre.is_empty()
        && entry.keys.iter().any(|Key(key, _)| {
            key.split_last()
                .is_some_and(|(genre, rest)| *genre == entry.genre && input == rest)
        })
}
fn suggest(entry: &Entry) -> Vec<&'static str> {
    let genre = GUIDE
        .iter()
        .find(|e| !entry.genre.is_empty() && e.shelf == entry.shelf);
    let mut result = Vec::new();
    for icon in entry
        .icons
        .iter()
        .chain(genre.into_iter().flat_map(|e| e.icons))
    {
        if !result.contains(icon) {
            result.push(*icon);
        }
    }
    result.truncate(SUGGESTIONS);
    result
}

pub fn guide_for(path: &[&str]) -> Option<&'static Entry> {
    let mut above: Option<&Entry> = None;
    for name in path {
        let text = search_key(name);
        let input = words(&text);
        if input.is_empty() {
            continue;
        }
        let mut highest = 0;
        let mut winner = None;
        for entry in GUIDE {
            let home = above.is_some_and(|parent| parent.shelf == entry.shelf);
            let mut score = entry
                .keys
                .iter()
                .map(|Key(key, everyday)| {
                    if *key == input {
                        100
                    } else if (home || !everyday) && within(key, &input) {
                        partial(key.len())
                    } else {
                        0
                    }
                })
                .max()
                .unwrap_or_default();
            if home && above.is_some_and(|p| !std::ptr::eq(p, entry)) {
                if shorthand(entry, &input) {
                    score = 101;
                }
                if score > 0 {
                    score += 12;
                }
            }
            if entry.shelf == "moods" {
                score = score.saturating_sub(5);
            }
            if score > highest {
                highest = score;
                winner = Some(entry);
            }
        }
        above = winner.or(above);
    }
    above
}

pub fn suggestions(path: &[&str]) -> Vec<&'static str> {
    guide_for(path).map_or_else(Vec::new, suggest)
}

pub fn find(query: &str, shelf: Option<&str>) -> Vec<&'static str> {
    search(query, shelf).map_or_else(Vec::new, |f| f.best)
}

#[derive(Debug)]
pub struct Found {
    pub entry: Option<&'static Entry>,
    pub best: Vec<&'static str>,
    pub related: Vec<&'static str>,
}

pub fn search(query: &str, shelf: Option<&str>) -> Option<Found> {
    let text = search_key(query);
    let input = words(&text);
    if input.is_empty() {
        return None;
    }
    let typed = input.join(" ");
    let mut entries = Vec::new();
    for entry in GUIDE {
        let score = if shelf == Some(entry.shelf) && shorthand(entry, &input) {
            101
        } else {
            entry
                .keys
                .iter()
                .enumerate()
                .map(|(i, Key(key, _))| {
                    let points = if *key == input {
                        100
                    } else if key.join(" ").starts_with(&typed) {
                        84
                    } else if begins(&input, key) {
                        72
                    } else if within(key, &input) {
                        partial(key.len())
                    } else {
                        0
                    };
                    points + usize::from(points > 0 && i == 0)
                })
                .max()
                .unwrap_or_default()
        };
        if score > 0 {
            entries.push((score, entry));
        }
    }
    let mut found = Vec::new();
    for drawing in DRAWINGS {
        let score = if drawing.name == input {
            3
        } else if drawing.name.join(" ").starts_with(&typed) || within(&input, drawing.name) {
            2
        } else {
            i32::from(input.concat().encode_utf16().count() > 2 && begins(&input, drawing.words))
        };
        if score > 0 {
            found.push((score, drawing.icon));
        }
    }
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    entries.sort_by_key(|x| std::cmp::Reverse(x.0));
    let entry = entries
        .first()
        .filter(|(score, _)| *score >= 100 || found.first().is_none_or(|x| x.0 < 2))
        .map(|(_, e)| *e);
    let mut beyond: Vec<_> = found.iter().map(|(_, icon)| *icon).collect();
    let best = if let Some(e) = entry {
        beyond.extend(
            entries
                .iter()
                .skip(1)
                .take(6)
                .flat_map(|(_, item)| item.icons),
        );
        suggest(e)
    } else {
        let first = found.first()?.1;
        let best = beyond.iter().take(SUGGESTIONS).copied().collect();
        beyond.extend(entries.iter().flat_map(|(_, item)| item.icons));
        let mut neighbors: Vec<_> = GUIDE
            .iter()
            .filter_map(|e| Some((e.icons.iter().position(|name| *name == first)?, e)))
            .collect();
        neighbors.sort_by_key(|(i, _)| *i);
        beyond.extend(neighbors.into_iter().take(6).flat_map(|(_, e)| e.icons));
        best
    };
    let mut seen: std::collections::HashSet<_> = best.iter().copied().collect();
    beyond.retain(|icon| seen.insert(*icon));
    Some(Found {
        entry,
        best,
        related: beyond,
    })
}
