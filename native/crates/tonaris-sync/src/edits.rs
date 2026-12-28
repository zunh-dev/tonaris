//! Only project client-visible edits. Capture, recovery, authorization and
//! server-generated effects remain authoritative on the stream.
use crate::{
    snapshot::Dirty,
    store::{identity, put, text, value},
};
use anyhow::{Context, Result};
use rusqlite::Connection;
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

pub fn project(
    db: &Connection,
    dirty: &mut Dirty,
    account: &str,
    envelope: &Value,
    stamp: i64,
) -> Result<()> {
    let name = text(envelope, "name")?;
    let args = &envelope["args"];
    if online(name)
        || name.starts_with("trash.")
        || matches!(name, "album.capture" | "album.import")
    {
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
    let membership = |dirty: &mut Dirty, album: &str, list: &str| -> Result<()> {
        let key = format!("{list}:{album}");
        if value(db, "membership", &key)?.is_null() {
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
    };
    match name {
        "album.delete" | "container.delete" | "field.delete" | "membership.remove"
        | "fieldValue.remove" | "link.remove" => row = Value::Null,
        "album.create" => {
            if !row.is_null() {
                return Ok(());
            }
            row = json!({"artworkUrl":null,"description":null});
            patch(&mut row, args)?;
            if let Some(list) = args["listId"].as_str() {
                membership(dirty, &id, list)?;
            }
        }
        "membership.add" => {
            return membership(dirty, text(args, "albumId")?, text(args, "listId")?);
        }
        "container.create" if row.is_null() => {
            row = json!({"description":null,"color":null,"icon":null});
            patch(&mut row, args)?;
        }
        "field.create" if row.is_null() => row = args.clone(),
        "field.addOption" | "field.removeOption" | "field.renameOption" => {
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

pub enum Retry {
    Gone,
    Unchanged,
    New(Value),
}
fn remaining(db: &Connection, args: &Value) -> Result<Vec<Value>> {
    let mut ids = Vec::new();
    for id in args["unitIds"].as_array().context("unitIds")? {
        if !value(db, "trashUnit", id.as_str().context("unit")?)?.is_null() {
            ids.push(id.clone());
        }
    }
    Ok(ids)
}

pub fn refresh(db: &Connection, account: &str, mut message: Value) -> Result<Retry> {
    let name = text(&message, "name")?.to_owned();
    let args = &message["args"];
    if online(&name) {
        return Ok(Retry::Unchanged);
    }
    if name == "trash.purge" {
        let left = remaining(db, args)?;
        if left.is_empty() {
            return Ok(Retry::Unchanged);
        }
        message["args"]["unitIds"] = Value::Array(left);
    } else if name == "trash.recover" {
        if value(db, "trashUnit", text(args, "unitId")?)?.is_null() {
            return Ok(Retry::Unchanged);
        }
    } else if name == "order.set" {
        let view = text(args, "viewKey")?;
        let mut keys = json!({});
        let mut base = json!({});
        for (id, key) in args["keys"].as_object().context("keys")? {
            let current = value(db, "position", &format!("{view}:{id}"))?;
            if current["key"] != *key {
                base[id] = current["key"].clone();
                keys[id] = key.clone();
            }
        }
        if keys == json!({}) {
            return Ok(Retry::Unchanged);
        }
        message["args"]["keys"] = keys;
        message["base"] = base;
    } else {
        let (kind, id) = target(&name, args, account)?;
        let mut current = value(db, &kind, &id)?;
        if matches!(kind.as_str(), "link" | "fieldValue")
            && value(db, "album", text(args, "albumId")?)?.is_null()
        {
            return Ok(Retry::Gone);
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
            _ if message.get("base").is_some() => {
                let mut base = json!({});
                let mut changed = false;
                for key in message["base"].as_object().context("missing base")?.keys() {
                    base[key] = current[key].clone();
                    changed |= current[key] != args[key];
                }
                if !changed {
                    return Ok(Retry::Unchanged);
                }
                message["base"] = base;
            }
            _ => (),
        }
    }
    Ok(Retry::New(message))
}
