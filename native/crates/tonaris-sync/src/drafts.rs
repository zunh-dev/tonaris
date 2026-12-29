//! Separate a person's input from the owner's data as soon as access changes.
//! These records have no target, base, current value or replay path.
use crate::store::text;
use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct Draft {
    pub id: String,
    pub name: String,
    pub input: Value,
}

fn keep_input(input: &mut serde_json::Map<String, Value>) {
    input.retain(|key, _| {
        matches!(
            key.as_str(),
            "title"
                | "artistCredit"
                | "originalYear"
                | "recordingYearStart"
                | "recordingYearEnd"
                | "isLive"
                | "releaseType"
                | "artworkUrl"
                | "description"
                | "name"
                | "icon"
                | "color"
                | "value"
                | "service"
                | "url"
                | "link"
        )
    });
}
impl Draft {
    /// Keep only the typed values of an edit rejected before local enqueue.
    pub fn from_mutation(m: &tonaris_core::wire::Mutation) -> Option<Self> {
        let message = serde_json::to_value(m).ok()?;
        let mut input = message["args"].as_object()?.clone();
        keep_input(&mut input);
        if input.is_empty() {
            return None;
        }
        Some(Self {
            id: m.mutation_id.clone(),
            name: message["name"].as_str()?.into(),
            input: Value::Object(input),
        })
    }
}
pub fn read(db: &Connection) -> Result<Vec<Draft>> {
    let mut statement = db.prepare("SELECT id,name,input FROM drafts ORDER BY rowid")?;
    let mut rows = statement.query([])?;
    let mut drafts = Vec::new();
    while let Some(row) = rows.next()? {
        drafts.push(Draft {
            id: row.get(0)?,
            name: row.get(1)?,
            input: serde_json::from_slice(row.get_ref(2)?.as_bytes()?)?,
        });
    }
    Ok(drafts)
}

fn allowed(
    db: &Connection,
    created: &mut HashSet<String>,
    name: &str,
    args: &Value,
    active: bool,
) -> Result<bool> {
    let new = match name {
        "container.create" | "album.create" => Some("id"),
        "album.capture" | "album.import" => Some("albumId"),
        _ => None,
    };
    for (field, kind) in [
        (
            "id",
            if name.starts_with("container.") {
                "container"
            } else {
                "album"
            },
        ),
        ("parentId", "container"),
        ("listId", "container"),
        ("albumId", "album"),
        ("fieldId", "field"),
    ] {
        let Some(id) = args[field].as_str() else {
            continue;
        };
        // Undo can restore the editor's last visible membership. Only the server
        // has the receipt to validate it. No album data survives locally.
        if active
            && field == "albumId"
            && name == "membership.add"
            && args["undoRemovalId"].is_string()
        {
            continue;
        }
        if new == Some(field) && active || created.contains(id) {
            continue;
        }
        if !db
            .prepare_cached("SELECT 1 FROM records WHERE kind=? AND id=?")?
            .exists([kind, id])?
        {
            return Ok(false);
        }
    }
    if let Some(key) = new
        && active
    {
        created.insert(text(args, key)?.into());
    }
    Ok(true)
}

pub fn recheck(db: &Connection, editable: bool) -> Result<()> {
    let mut created = HashSet::new();
    let mut removed = HashSet::new();
    let mut statement =
        db.prepare("SELECT envelope,stage,dismissed,dependencies FROM saves ORDER BY clock")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let message: Value = serde_json::from_slice(row.get_ref(0)?.as_bytes()?)?;
        let name = text(&message, "name")?;
        let id = text(&message, "mutationId")?;
        let stage = row.get_ref(1)?.as_str()?;
        let active = matches!(stage, "pending" | "unconfirmed" | "waiting" | "delayed");
        let dependencies: Vec<String> = serde_json::from_slice(row.get_ref(3)?.as_bytes()?)?;
        if editable
            && !dependencies.iter().any(|key| removed.contains(key))
            && allowed(db, &mut created, name, &message["args"], active)?
        {
            continue;
        }
        removed.insert(id.to_owned());
        if !row.get::<_, bool>(2)? && !matches!(stage, "confirmed" | "waiting" | "delayed") {
            let mut input = message["args"].as_object().context("missing args")?.clone();
            keep_input(&mut input);
            if !input.is_empty() {
                db.execute(
                    "INSERT INTO drafts(id,name,input) VALUES(?,?,?)",
                    params![id, name, serde_json::to_string(&input)?],
                )?;
            }
        }
    }
    for id in removed {
        db.execute("DELETE FROM saves WHERE id=?", [id])?;
    }
    Ok(())
}
