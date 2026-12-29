//! Only project client-visible edits. Capture, recovery, authorization and
//! server-generated effects remain authoritative on the stream.
use crate::{
    snapshot::Dirty,
    store::{identity, put, text, value},
};
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::{Value, json};
use std::collections::HashMap;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Default)]
pub struct Creators(HashMap<String, String>);
impl Creators {
    pub fn dependencies(&mut self, mutation: &Value) -> Result<Vec<String>> {
        let name = text(mutation, "name")?;
        let args = &mutation["args"];
        let mut references = Vec::new();
        let mut creates = Vec::new();
        let fields: &[&str] = match name {
            "album.create" => {
                creates.push(&args["id"]);
                &["listId"]
            }
            "album.capture" | "album.import" => {
                creates.push(&args["albumId"]);
                &["listId"]
            }
            "container.create" => {
                creates.push(&args["id"]);
                &["parentId"]
            }
            "field.create" => {
                creates.push(&args["id"]);
                for option in args["options"].as_array().into_iter().flatten() {
                    creates.push(&option["id"]);
                }
                &[]
            }
            "field.addOption" => {
                creates.push(&args["id"]);
                &["fieldId"]
            }
            "field.removeOption" | "field.renameOption" => &["fieldId", "optionId"],
            "container.move" => &["id", "parentId"],
            "album.delete" | "container.delete" => {
                creates.push(&args["unitId"]);
                &["id"]
            }
            "trash.recover" => &["unitId", "parentId"],
            "trash.purge" => {
                references.extend(
                    args["unitIds"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str),
                );
                &[]
            }
            "membership.add" | "membership.remove" => &["listId", "albumId"],
            "link.set" | "link.remove" => &["albumId"],
            "fieldValue.set" | "fieldValue.remove" | "fieldValue.apply" => &["albumId", "fieldId"],
            "view.set" | "order.set" => &["viewKey"],
            "share.copy" => {
                creates.push(&args["copyId"]);
                &["parentId"]
            }
            "share.invite" | "share.setLink" | "share.leave" | "share.removeReference" => {
                &["containerId"]
            }
            "share.revokePerson" | "people.remove" => &["personId"],
            _ if name.starts_with("share.") => &["grantId"],
            _ => &["id"],
        };
        references.extend(fields.iter().filter_map(|&key| args[key].as_str()));
        if name == "order.set" {
            references.extend(
                args["keys"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.keys())
                    .map(String::as_str),
            );
        }
        let mut dependencies = vec![];
        for id in references {
            if let Some(creator) = self.0.get(id)
                && !dependencies.contains(creator)
            {
                dependencies.push(creator.clone());
            }
        }
        let owner = text(mutation, "mutationId")?;
        for id in creates {
            self.0
                .entry(id.as_str().context("missing created id")?.into())
                .or_insert_with(|| owner.into());
        }
        Ok(dependencies)
    }
}

fn target(name: &str, args: &Value, account: &str) -> Result<(String, String)> {
    let kind = name.split('.').next().context("missing target")?;
    let key = match name {
        "field.addOption" | "field.removeOption" | "field.renameOption" => {
            text(args, "fieldId")?.to_owned()
        }
        "album.capture" | "album.import" => text(args, "albumId")?.to_owned(),
        _ => identity(kind, args, account)?,
    };
    Ok((kind.into(), key))
}
fn patch(row: &mut Value, args: &Value) -> Result<()> {
    for (field, v) in args.as_object().context("invalid args")? {
        if field != "listId" {
            row[field] = v.clone();
        }
    }
    Ok(())
}
fn option(row: &mut Value, name: &str, args: &Value) {
    let Some(options) = row["options"].as_array_mut() else {
        return;
    };
    match name {
        "field.addOption" if !options.iter().any(|o| o["id"] == args["id"]) => {
            options.push(json!({"id":args["id"],"label":args["label"]}));
        }
        "field.removeOption" => options.retain(|o| o["id"] != args["optionId"]),
        "field.renameOption" => {
            if let Some(o) = options.iter_mut().find(|o| o["id"] == args["optionId"]) {
                o["label"] = args["label"].clone();
            }
        }
        _ => (),
    }
}

// Use the same overlay as the primary deletion so a rejected edit restores
// list counts, Unsorted, detail and order together in the next snapshot.
fn hide_related(db: &Connection, dirty: &mut Dirty, kind: &str, id: &str) -> Result<()> {
    let mut stack = vec![(kind.to_owned(), id.to_owned())];
    while let Some((kind, id)) = stack.pop() {
        let refs: &[(&str, &str)] = match kind.as_str() {
            "album" => &[
                ("membership", "target"),
                ("link", "owner"),
                ("fieldValue", "owner"),
                ("position", "target"),
            ],
            "container" => &[
                ("container", "owner"),
                ("membership", "owner"),
                ("position", "owner"),
                ("position", "target"),
                ("view", "id"),
            ],
            "field" => &[("fieldValue", "target")],
            _ => continue,
        };
        for &(child, column) in refs {
            let ids: Vec<String> = db
                .prepare_cached(&format!(
                    "SELECT id FROM records WHERE kind=? AND {column}=? AND visible!='null'"
                ))?
                .query_map([child, &id], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for key in ids {
                put(db, dirty, child, &key, &Value::Null, true)?;
                if child == "container" {
                    stack.push((child.into(), key));
                }
            }
        }
    }
    Ok(())
}

pub fn projectable(name: &str) -> bool {
    !online(name)
        && !name.starts_with("trash.")
        && !matches!(name, "album.capture" | "album.import")
}

// Predict the same personal placement as DS-51 until the server change arrives.
fn unsorted_top(db: &Connection, dirty: &mut Dirty, album: &str, always: bool) -> Result<()> {
    let first:Option<String>=db.prepare_cached("SELECT min(json_extract(visible,'$.key')) FROM records WHERE kind='position' AND owner='unsorted' AND target<>? AND visible!='null'")?.query_row([album],|r|r.get(0))?;
    if (always || first.is_some())
        && let Some(key) = tonaris_core::position::between(None, first.as_deref())
    {
        let row = json!({"viewKey":"unsorted","itemId":album,"key":key});
        put(
            db,
            dirty,
            "position",
            &format!("unsorted:{album}"),
            &row,
            true,
        )?;
    }
    Ok(())
}

fn forget(db: &Connection, dirty: &mut Dirty, view: &str, album: &str) -> Result<()> {
    let id = format!("{view}:{album}");
    if !value(db, "position", &id)?.is_null() {
        put(db, dirty, "position", &id, &Value::Null, true)?;
    }
    Ok(())
}

fn remove_entry(db: &Connection, dirty: &mut Dirty, row: &Value) -> Result<()> {
    if row.is_null() {
        return Ok(());
    }
    let album = text(row, "albumId")?;
    let list = text(row, "listId")?;
    forget(db, dirty, list, album)?;
    let other:bool=db.prepare_cached("SELECT EXISTS(SELECT 1 FROM records WHERE kind='membership' AND target=? AND owner<>? AND visible!='null')")?.query_row([album,list],|r|r.get(0))?;
    if !other {
        unsorted_top(db, dirty, album, true)?;
    }
    Ok(())
}

fn deselect(db: &Connection, dirty: &mut Dirty, field: &str, option: &str) -> Result<()> {
    let ids: Vec<String> = db
        .prepare_cached(
            "SELECT id FROM records WHERE kind='fieldValue' AND target=? AND visible!='null'",
        )?
        .query_map([field], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let mut row = value(db, "fieldValue", &id)?;
        if tonaris_core::fields::deselect(&mut row["value"], option) {
            put(db, dirty, "fieldValue", &id, &row, true)?;
        }
    }
    Ok(())
}

fn membership(
    db: &Connection,
    stamp: i64,
    dirty: &mut Dirty,
    album: &str,
    list: &str,
) -> Result<()> {
    let key = format!("{list}:{album}");
    if value(db, "membership", &key)?.is_null() {
        forget(db, dirty, "unsorted", album)?;
        let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(stamp) * 1_000_000)?
            .format(&Rfc3339)?;
        put(
            db,
            dirty,
            "membership",
            &key,
            &json!({"listId":list,"albumId":album,"addedAt":at}),
            true,
        )?;
    }
    Ok(())
}

pub fn project(
    db: &Connection,
    dirty: &mut Dirty,
    account: &str,
    envelope: &Value,
    stamp: i64,
) -> Result<()> {
    let name = text(envelope, "name")?;
    let args = &envelope["args"];
    if !projectable(name) {
        return Ok(());
    }
    if name == "order.set" {
        for (item, key) in args["keys"].as_object().context("keys")? {
            let view = text(args, "viewKey")?;
            let row = if key.is_null() {
                Value::Null
            } else {
                json!({"viewKey":view,"itemId":item,"key":key})
            };
            put(db, dirty, "position", &format!("{view}:{item}"), &row, true)?;
        }
        return Ok(());
    }
    let (kind, id) = target(name, args, account)?;
    let mut row = value(db, &kind, &id)?;

    match name {
        "album.delete" | "container.delete" | "field.delete" => {
            hide_related(db, dirty, &kind, &id)?;
            row = Value::Null;
        }
        "membership.remove" => {
            remove_entry(db, dirty, &row)?;
            row = Value::Null;
        }
        "link.remove" | "fieldValue.remove" => row = Value::Null,
        "album.create" => {
            if !row.is_null() {
                return Ok(());
            }
            row = json!({"artworkUrl":null,"description":null});
            patch(&mut row, args)?;
            if let Some(list) = args["listId"].as_str() {
                membership(db, stamp, dirty, &id, list)?;
            } else {
                unsorted_top(db, dirty, &id, false)?;
            }
        }
        "membership.add" => {
            return membership(
                db,
                stamp,
                dirty,
                text(args, "albumId")?,
                text(args, "listId")?,
            );
        }
        "container.create" if row.is_null() => {
            row = json!({"description":null,"color":null,"icon":null});
            patch(&mut row, args)?;
        }
        "field.create" if row.is_null() => row = args.clone(),
        "field.addOption" | "field.removeOption" | "field.renameOption" => {
            if name == "field.removeOption" {
                deselect(db, dirty, &id, text(args, "optionId")?)?;
            }
            option(&mut row, name, args);
        }
        "fieldValue.apply" if row.is_null() => {
            row = args.clone();
            row["value"] = Value::Null;
        }
        "fieldValue.apply" | "container.create" | "field.create" => return Ok(()),
        "link.set" => row = args.clone(),
        "view.set" => {
            if row.is_null() {
                row = json!({"sortMode":null,"sortDir":null,"layout":null,"grouped":null});
            }
            if args.get("layout").is_some() && args.get("gatefold").is_none() {
                row["gatefold"] = Value::Null;
            }
            patch(&mut row, args)?;
        }
        _ if row.is_null() => return Ok(()),
        _ => {
            patch(&mut row, args)?;
            if name == "field.changeType"
                && !matches!(
                    args["type"].as_str(),
                    Some("single_choice" | "multiple_choice")
                )
            {
                row["options"] = json!([]);
            }
            if name == "album.setArtwork" {
                row.as_object_mut()
                    .context("album")?
                    .remove("artworkSignature");
            }
        }
    }
    put(db, dirty, &kind, &id, &row, true)
}

pub fn online(name: &str) -> bool {
    name.starts_with("share.") || name.starts_with("account.") || name.starts_with("people.")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Retry {
    Gone,
    Unchanged,
    New(Value),
}
// A conflict can win the race with its change event. Keep the server’s
// field values until the same record is delivered by the stream.
pub fn note_conflict(db: &Connection, account: &str, id: &str, body: &Value) -> Result<()> {
    let raw: String = db.query_row("SELECT envelope FROM saves WHERE id=?", [id], |r| r.get(0))?;
    let item: Value = serde_json::from_str(&raw)?;
    let args = &item["args"];
    let name = text(&item, "name")?;
    for field in body["conflicts"].as_array().into_iter().flatten() {
        let key = text(field, "field")?;
        let (kind, record) = if name == "order.set" {
            (
                "position".into(),
                format!("{}:{key}", text(args, "viewKey")?),
            )
        } else {
            target(name, args, account)?
        };
        db.execute(
            "INSERT OR REPLACE INTO conflict_values VALUES(?,?,?,?,?)",
            params![id, kind, record, key, field["current"].to_string()],
        )?;
    }
    Ok(())
}
fn saved(db: &Connection, kind: &str, id: &str) -> Result<Value> {
    let raw: Option<String> = db
        .prepare_cached("SELECT body FROM records WHERE kind=? AND id=?")?
        .query_row([kind, id], |row| row.get(0))
        .optional()?
        .flatten();
    Ok(serde_json::from_str(raw.as_deref().unwrap_or("null"))?)
}

fn remaining(db: &Connection, args: &Value) -> Result<Vec<Value>> {
    let mut ids = Vec::new();
    for id in args["unitIds"].as_array().context("unitIds")? {
        if !saved(db, "trashUnit", id.as_str().context("unit")?)?.is_null() {
            ids.push(id.clone());
        }
    }
    Ok(ids)
}

fn retry_fields(message: &mut Value, current: &Value) -> Result<bool> {
    let name = text(message, "name")?.to_owned();
    let mut args = message["args"].clone();
    let mut base = json!({});
    let mut changed = false;
    for key in message["base"].as_object().context("missing base")?.keys() {
        let mut old = current[key].clone();
        if key == "gatefold" && name == "defaults.set" && old.is_null() {
            old = json!(false);
        }
        let equal = match key.as_str() {
            "value" | "hiddenServices" if old.is_array() && args[key].is_array() => {
                let old = old.as_array().context("old choices")?;
                let new = args[key].as_array().context("new choices")?;
                old.len() == new.len() && old.iter().all(|item| new.contains(item))
            }
            "serviceOrder" => {
                let ordered = |v: &Value| -> Result<Value> {
                    let selected: Vec<tonaris_core::wire::Service> =
                        serde_json::from_value(v.clone())?;
                    Ok(serde_json::to_value(
                        tonaris_core::links::services_in_order(&selected),
                    )?)
                };
                args[key] = ordered(&args[key])?;
                ordered(&old)? == args[key]
            }
            _ => old == args[key],
        };
        if !equal {
            changed = true;
        }
        // View mode and direction form a single setting and must travel together.
        let paired = name == "view.set" && matches!(key.as_str(), "sortDir" | "sortMode")
            || matches!(name.as_str(), "view.set" | "defaults.set")
                && matches!(key.as_str(), "layout" | "gatefold");
        if equal && !paired {
            args.as_object_mut().context("missing args")?.remove(key);
        } else {
            base[key] = old;
        }
    }
    message["base"] = base;
    message["args"] = args;
    Ok(changed)
}

fn order_retry(
    db: &Connection,
    mut message: Value,
    known: &HashMap<String, Value>,
) -> Result<Retry> {
    let args = &message["args"];
    let view = text(args, "viewKey")?;
    let mut keys = json!({});
    let mut base = json!({});
    for (id, key) in args["keys"].as_object().context("keys")? {
        let current = saved(db, "position", &format!("{view}:{id}"))?;
        let latest = known.get(id).unwrap_or_else(|| &current["key"]);
        if latest != key {
            base[id] = latest.clone();
            keys[id] = key.clone();
        }
    }
    if keys == json!({}) {
        return Ok(Retry::Unchanged);
    }
    message["args"]["keys"] = keys;
    message["base"] = base;
    Ok(Retry::New(message))
}

pub fn refresh(db: &Connection, account: &str, mut message: Value) -> Result<Retry> {
    let name = text(&message, "name")?.to_owned();
    let args = &message["args"];
    if online(&name) {
        return Ok(Retry::Unchanged);
    }
    let mut statement =
        db.prepare_cached("SELECT field,current FROM conflict_values WHERE save=?")?;
    let mut fields = statement.query([text(&message, "mutationId")?])?;
    let mut known = HashMap::<String, Value>::new();
    while let Some(row) = fields.next()? {
        known.insert(
            row.get(0)?,
            serde_json::from_slice(row.get_ref(1)?.as_bytes()?)?,
        );
    }
    // A view may refer to a shared descendant absent from the owned collection.
    // Only the server can decide whether that view still exists.
    if name.starts_with("fieldValue.") && saved(db, "field", text(args, "fieldId")?)?.is_null() {
        return Ok(Retry::Gone);
    }
    if name == "trash.purge" {
        let left = remaining(db, args)?;
        if left.is_empty() {
            return Ok(Retry::Unchanged);
        }
        message["args"]["unitIds"] = Value::Array(left);
    } else if name == "trash.recover" {
        if saved(db, "trashUnit", text(args, "unitId")?)?.is_null() {
            return Ok(Retry::Unchanged);
        }
    } else if name == "order.set" {
        return order_retry(db, message, &known);
    } else {
        let (kind, id) = target(&name, args, account)?;
        let mut current = saved(db, &kind, &id)?;
        if matches!(kind.as_str(), "link" | "fieldValue")
            && saved(db, "album", text(args, "albumId")?)?.is_null()
        {
            return Ok(Retry::Gone);
        }
        if name == "field.renameOption" {
            if let Some(label) = known.get("label")
                && let Some(o) = current["options"]
                    .as_array_mut()
                    .and_then(|items| items.iter_mut().find(|o| o["id"] == args["optionId"]))
            {
                o["label"] = label.clone();
            }
        } else if current.is_object() || matches!(name.as_str(), "view.set" | "link.set") {
            for (field, latest) in known {
                current[field] = latest;
            }
        }
        match name.as_str() {
            "album.create" | "album.capture" | "album.import" | "field.create"
            | "container.create" | "membership.add" | "fieldValue.apply" => {
                if !current.is_null() {
                    return Ok(Retry::Unchanged);
                }
            }
            "album.delete" | "field.delete" | "container.delete" | "membership.remove"
            | "fieldValue.remove"
                if current.is_null() =>
            {
                return Ok(Retry::Unchanged);
            }
            "field.addOption" | "field.removeOption" | "field.renameOption" => {
                if current.is_null() {
                    return Ok(Retry::Gone);
                }
                let before = current.clone();
                option(&mut current, &name, args);
                if name == "field.renameOption" {
                    let Some(item) = before["options"]
                        .as_array()
                        .and_then(|o| o.iter().find(|o| o["id"] == args["optionId"]))
                    else {
                        return Ok(Retry::Gone);
                    };
                    message["base"] = json!({"label":item["label"]});
                }
                if before == current {
                    return Ok(Retry::Unchanged);
                }
            }
            "link.remove" => {
                if current.is_null() {
                    return Ok(Retry::Unchanged);
                }
                message["base"] = json!({"url":current["url"]});
            }
            _ if current.is_null() && !matches!(name.as_str(), "view.set" | "link.set") => {
                return Ok(Retry::Gone);
            }
            _ if message.get("base").is_some() && !retry_fields(&mut message, &current)? => {
                return Ok(Retry::Unchanged);
            }
            _ => (),
        }
    }
    Ok(Retry::New(message))
}
