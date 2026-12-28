//! Borrow the active snapshot. Shared views get their own tree so paths never
//! walk into inaccessible ancestors.
use crate::{
    normalize::{name_key, space},
    tables::{MAX_CONTAINER_DEPTH, MAX_NAME_LENGTH},
    wire::{Container, ContainerColor, ContainerIcon, ContainerKind},
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, PartialEq, Eq)]
pub enum MoveError {
    Missing,
    NotFolder,
    Cycle,
    TooDeep,
    Duplicate,
    Blank,
    TooLong,
}

#[derive(Debug)]
pub struct Tree<'a> {
    rows: HashMap<&'a str, &'a Container>,
    children: HashMap<&'a str, Vec<&'a Container>>,
    roots: Vec<&'a Container>,
}
impl<'a> Tree<'a> {
    pub fn new(rows: &'a [Container]) -> Self {
        let mut tree = Self {
            rows: rows.iter().map(|r| (r.id.as_str(), r)).collect(),
            children: HashMap::new(),
            roots: Vec::new(),
        };
        for row in rows {
            if let Some(parent) = row.parent_id.as_deref()
                && tree.rows.contains_key(parent)
            {
                tree.children.entry(parent).or_default().push(row);
            } else {
                tree.roots.push(row);
            }
        }
        tree
    }
    pub fn children(&self, parent: Option<&str>) -> &[&'a Container] {
        parent.map_or(&self.roots, |key| {
            self.children.get(key).map_or(&[] as &[_], Vec::as_slice)
        })
    }

    pub fn path(&self, id: &str) -> Vec<&'a Container> {
        let mut path = Vec::new();
        let mut seen = HashSet::new();
        let mut next = self.rows.get(id);
        while let Some(&row) = next {
            if !seen.insert(&row.id) {
                break;
            }
            path.push(row);
            next = row.parent_id.as_deref().and_then(|p| self.rows.get(p));
        }
        path.reverse();
        path
    }
    pub fn color(&self, id: &str) -> Option<&'a ContainerColor> {
        self.path(id)
            .into_iter()
            .rev()
            .find_map(|r| r.color.as_ref())
    }

    /// # Errors
    /// Check a proposed name against active siblings of either kind. Exclude
    /// the item being renamed or moved so case-only changes remain valid.
    pub fn check_name(
        &self,
        parent: Option<&str>,
        name: &str,
        exclude: Option<&str>,
    ) -> Result<(), MoveError> {
        let name = name.trim_matches(space);
        if name.is_empty() {
            return Err(MoveError::Blank);
        }
        if name.chars().count() > MAX_NAME_LENGTH {
            return Err(MoveError::TooLong);
        }
        let key = name_key(name);
        if self
            .children(parent)
            .iter()
            .any(|row| Some(row.id.as_str()) != exclude && name_key(&row.name) == key)
        {
            return Err(MoveError::Duplicate);
        }
        Ok(())
    }

    /// # Errors
    /// Reports an invalid destination, cycle or depth beyond the collection limit.
    pub fn check_move(&self, id: &str, parent: Option<&str>) -> Result<(), MoveError> {
        let source = self.rows.get(id).ok_or(MoveError::Missing)?;
        let above = if let Some(destination) = parent {
            if self.rows.get(destination).ok_or(MoveError::Missing)?.kind != ContainerKind::Folder {
                return Err(MoveError::NotFolder);
            }
            let path = self.path(destination);
            if path.iter().any(|r| r.id == id) {
                return Err(MoveError::Cycle);
            }
            path.len()
        } else {
            0
        };
        self.check_name(parent, &source.name, Some(id))?;
        let mut stack = vec![(*source, above + 1)];
        let mut seen = HashSet::new();
        while let Some((row, d)) = stack.pop() {
            if !seen.insert(&row.id) {
                return Err(MoveError::Cycle);
            }
            if d > MAX_CONTAINER_DEPTH {
                return Err(MoveError::TooDeep);
            }
            stack.extend(
                self.children(Some(&row.id))
                    .iter()
                    .map(|child| (*child, d + 1)),
            );
        }
        Ok(())
    }
}

pub fn glyph(row: &Container) -> &str {
    match row.icon.as_ref() {
        Some(icon) if !matches!(icon, ContainerIcon::Unknown(_)) => icon.as_str(),
        _ if row.kind == ContainerKind::Folder => "folder",
        _ => "list",
    }
}
