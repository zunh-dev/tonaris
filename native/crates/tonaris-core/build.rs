//! Compile the versioned API snapshot with the crate. No server, schema registry or JS
//! runtime is needed by Cargo. The sync and client crates share these exact declarations.
use heck::{ToSnakeCase, ToUpperCamelCase};
use serde_json::Value;
use std::io::Write;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fmt::Write as _,
    fs,
    path::PathBuf,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const API: &str = "../../../apps/api/openapi/v1.json";
const FOLDS: &str = "../../../packages/domain/fixtures/CaseFolding-18.0.0.txt";

#[derive(Default)]
struct Models {
    source: String,
    records: BTreeSet<String>,
    entities: BTreeMap<String, String>,
    enums: BTreeMap<Vec<String>, String>,
}

fn nullable(s: &Value) -> bool {
    s["type"]
        .as_array()
        .is_some_and(|ts| ts.iter().any(|t| t == "null"))
        || s["anyOf"]
            .as_array()
            .is_some_and(|ts| ts.iter().any(|t| t["type"] == "null"))
}

fn values(s: &Value) -> Vec<String> {
    s["enum"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn rust_field(key: &str) -> String {
    match key {
        "type" => "r#type".into(),
        "match" => "r#match".into(),
        "ref" => "r#ref".into(),
        "self" => "self_value".into(),
        _ => key.to_snake_case(),
    }
}

impl Models {
    fn choice(&mut self, name: &str, options: Vec<String>) -> Result<String> {
        if let Some(existing) = self.enums.get(&options) {
            return Ok(existing.clone());
        }
        let mut variants = String::new();
        for value in &options {
            let mut id = value.to_upper_camel_case();
            if id.chars().next().is_some_and(|c| c.is_ascii_digit())
                || matches!(id.as_str(), "Self" | "Unknown")
            {
                id.insert_str(0, "Value");
            }
            write!(variants, "{id} => {value:?},")?;
        }
        writeln!(self.source, "open_enum!({name} {{ {variants} }});")?;
        self.enums.insert(options, name.into());
        Ok(name.to_owned())
    }

    fn field_type(&mut self, name: &str, s: &Value) -> Result<String> {
        let options = values(s);
        if !options.is_empty() {
            return self.choice(name, options);
        }
        let kind = s["type"].as_str().or_else(|| s["type"][0].as_str());
        match kind {
            Some("array") => Ok(format!(
                "Vec<{}>",
                self.field_type(&format!("{name}Item"), &s["items"])?
            )),
            Some("object") if s["properties"].is_object() => {
                self.record(name, s)?;
                Ok(name.into())
            }
            Some("object") if s["additionalProperties"].is_object() => {
                let item = &s["additionalProperties"];
                let mut ty = self.field_type(&format!("{name}Entry"), item)?;
                if nullable(item) {
                    ty = format!("Option<{ty}>");
                }
                Ok(format!("std::collections::BTreeMap<String, {ty}>"))
            }
            Some("integer") => Ok(if s["minimum"].as_u64().is_some()
                || s["exclusiveMinimum"].as_u64().is_some()
            {
                "u64"
            } else {
                "i64"
            }
            .into()),
            Some("number") => Ok("serde_json::Number".into()),
            Some("boolean") => Ok("bool".into()),
            Some("string") => Ok("String".into()),
            _ => {
                if let Some(types) = s["anyOf"].as_array() {
                    let non_null: Vec<_> = types.iter().filter(|v| v["type"] != "null").collect();
                    if let [v] = non_null.as_slice() {
                        return self.field_type(name, v);
                    }
                    if non_null.iter().all(|v| v["type"] == "string") {
                        return Ok("String".into());
                    }
                    if non_null.len() == 3
                        && non_null[0]["type"] == "string"
                        && non_null[1]["type"] == "boolean"
                        && non_null[2]["type"] == "array"
                    {
                        return Ok("FieldContent".into());
                    }
                }
                // Opaque results, arbitrary conflict values and provider metadata.
                Ok("Value".into())
            }
        }
    }

    fn record(&mut self, name: &str, s: &Value) -> Result<()> {
        if !self.records.insert(name.to_owned()) {
            return Ok(());
        }
        let props = s["properties"]
            .as_object()
            .ok_or_else(|| format!("{name} has no properties"))?;
        let mut fields = String::new();
        for (key, schema) in props {
            let required = s["required"]
                .as_array()
                .is_some_and(|keys| keys.iter().any(|k| k == key));
            let field = rust_field(key);
            let mut ty = match (name, key.as_str()) {
                ("Bootstrap", "defaults") => "Defaults".into(),
                ("Bootstrap" | "SharedSnapshot", _) if self.entities.contains_key(key) => {
                    format!("Vec<{}>", self.entities[key])
                }
                ("KnownOutcomeFailed", "problem") => "Problem".into(),
                ("ApprovalScope", "sharing") => {
                    self.tagged("KnownSharing", "kind", &schema["items"])?;
                    "Vec<Sharing>".into()
                }
                ("MutationResult", "outcome") => "Outcome".into(),
                ("BatchResult", "items") => "Vec<MutationResult>".into(),
                ("FieldValue", "value") => "FieldContent".into(),
                _ => self.field_type(&format!("{name}{}", key.to_upper_camel_case()), schema)?,
            };
            write!(fields, "#[serde(rename = {key:?})]")?;
            if nullable(schema) {
                ty = format!("Option<{ty}>");
            }
            if !required {
                write!(
                    fields,
                    "#[serde(default,skip_serializing_if=\"Option::is_none\")]"
                )?;
                if nullable(schema) || ty == "Value" {
                    write!(fields, "#[serde(deserialize_with=\"present\")]")?;
                }
                ty = format!("Option<{ty}>");
            }
            if required && nullable(schema) {
                write!(fields, "#[serde(deserialize_with=\"required_nullable\")]")?;
            }
            writeln!(fields, "pub {field}: {ty},")?;
        }
        if matches!(name, "Bootstrap" | "SharedSnapshot" | "Defaults")
            || self.entities.values().any(|entry| entry == name)
        {
            fields
                .push_str("#[serde(flatten)] pub extra: std::collections::BTreeMap<String,Value>,");
        }
        writeln!(
            self.source,
            "#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)] pub struct {name} {{ {fields} }}"
        )?;
        Ok(())
    }

    fn tagged(&mut self, name: &str, tag: &str, s: &Value) -> Result<()> {
        let variants = s["oneOf"].as_array().ok_or("missing union")?;
        let mut body = String::new();
        let mut names = Vec::new();
        for variant in variants {
            let mut record = variant.clone();
            let props = record["properties"]
                .as_object_mut()
                .ok_or("missing variant fields")?;
            let label = props.remove(tag).ok_or("missing tag")?;
            let label = label["const"].as_str().ok_or("missing tag name")?;
            names.push(label.to_owned());
            let id = label.to_upper_camel_case();
            if tag == "name" {
                props.remove("mutationId");
            }
            let ty = format!("{name}{id}");
            self.record(&ty, &record)?;
            writeln!(body, "#[serde(rename={label:?})] {id}({ty}),")?;
        }
        writeln!(
            self.source,
            "#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)] #[serde(tag={tag:?})] pub enum {name} {{ {body} }}"
        )?;
        writeln!(
            self.source,
            "impl {name} {{pub const NAMES:&'static [&'static str]=&{names:?};}}"
        )?;
        Ok(())
    }
}

// Bind stream variants to their corresponding snapshot rows. Unrelated new
// snapshot properties go through the ordinary field generator.
fn records(m: &mut Models, change: &Value, props: &Value) -> Result<()> {
    let mut variants = String::new();
    for variant in change["oneOf"]
        .as_array()
        .ok_or("missing change variants")?
    {
        let tag = variant["properties"]["entity"]["const"]
            .as_str()
            .ok_or("missing entity tag")?;
        let name = tag.to_upper_camel_case();
        let data = &variant["properties"]["data"];
        let key = format!("{tag}s");
        let body = if props[&key]["items"]["properties"].is_object() {
            m.entities.insert(key.clone(), name.clone());
            &props[&key]["items"]
        } else if props[tag]["properties"].is_object() {
            &props[tag]
        } else {
            // A future stream-only change has no row in this client's local copy.
            continue;
        };
        m.record(&name, body)?;
        let ty = if nullable(data) {
            format!("Option<{name}>")
        } else {
            name.clone()
        };
        write!(variants, "{name}({ty}) => {tag:?},")?;
    }
    writeln!(m.source, "records!{{{variants}}}")?;
    Ok(())
}

fn wire() -> Result<String> {
    let doc: Value = serde_json::from_slice(&fs::read(API)?)?;
    let response = |path: &str, method: &str| {
        &doc["paths"][path][method]["responses"]["200"]["content"]["application/json"]["schema"]
    };
    let bootstrap = response("/v1/sync/bootstrap", "get");
    let props = &bootstrap["properties"];
    let mut m = Models::default();
    for (name, key, property) in [
        ("ReleaseType", "albums", "releaseType"),
        ("ContainerKind", "containers", "kind"),
        ("ContainerColor", "containers", "color"),
        ("ContainerIcon", "containers", "icon"),
        ("Service", "links", "service"),
        ("FieldType", "fields", "type"),
        ("SortMode", "views", "sortMode"),
        ("SortDir", "views", "sortDir"),
        ("Layout", "views", "layout"),
    ] {
        m.choice(name, values(&props[key]["items"]["properties"][property]))?;
    }
    let components = &doc["components"]["schemas"];
    m.choice(
        "ErrorCode",
        values(&components["Problem"]["properties"]["code"]),
    )?;
    m.choice(
        "Operation",
        values(&components["Change"]["oneOf"][0]["properties"]["op"]),
    )?;
    records(&mut m, &components["Change"], props)?;
    m.record("Bootstrap", bootstrap)?;
    for key in ["StreamLive", "StreamReset", "SharedInvalidate", "Problem"] {
        m.record(key, &components[key])?;
    }
    let mutations = &doc["paths"]["/v1/mutations"]["post"]["requestBody"]["content"]["application/json"]
        ["schema"];
    m.tagged("Command", "name", mutations)?;
    let result = response("/v1/mutations", "post");
    m.tagged("KnownOutcome", "status", &result["properties"]["outcome"])?;
    m.record("MutationResult", result)?;
    m.record("BatchResult", response("/v1/batches", "post"))?;
    for (path, name) in [
        ("me", "Account"),
        ("me/favorites", "Favorites"),
        ("sharing", "Audience"),
        ("admin/admissions", "Admissions"),
        ("admin/members", "Members"),
        ("admin/operations", "Operations"),
        ("account/email-change", "EmailChange"),
        ("clients/desktop", "DesktopVersion"),
        ("shared", "Shared"),
        ("shared/{id}", "SharedSnapshot"),
        ("invitations", "Invitations"),
        ("containers/{id}/sharing", "ShareSettings"),
        ("shared/{id}/copy", "CopyPreview"),
        ("people", "People"),
        ("people/{id}", "Person"),
        ("history", "History"),
        ("history/organization", "Organization"),
        ("approvals", "Approvals"),
        ("approvals/{id}", "Approval"),
        ("proposals/{id}", "Proposal"),
        ("search", "SearchResults"),
    ] {
        m.record(name, response(&format!("/v1/{path}"), "get"))?;
    }
    for (path, name) in [
        ("account/passkeys", "Passkey"),
        ("connections", "Connection"),
    ] {
        m.record(name, &response(&format!("/v1/{path}"), "get")["items"])?;
    }
    let params = doc["paths"]["/v1/search"]["get"]["parameters"]
        .as_array()
        .ok_or("search parameters")?;
    for (name, key, constant) in [
        ("q", "maxLength", "SEARCH_LENGTH"),
        ("limit", "maximum", "SEARCH_LIMIT"),
        ("limit", "default", "SEARCH_PREVIEW"),
    ] {
        let n = params
            .iter()
            .find(|p| p["name"] == name)
            .and_then(|p| p["schema"][key].as_u64())
            .ok_or("search bound")?;
        writeln!(m.source, "pub const {constant}:usize={n};")?;
    }
    Ok(m.source)
}

fn folds() -> Result<String> {
    let mut data = String::from("static FOLD:&[(char,&str)]=&[");
    for line in fs::read_to_string(FOLDS)?.lines() {
        let mut cols = line.split(';').map(str::trim);
        let Some(cp) = cols.next() else { continue };
        if !matches!(cols.next(), Some("C" | "F")) {
            continue;
        }
        let letter = |value: &str| -> Result<char> {
            char::from_u32(u32::from_str_radix(value, 16)?).ok_or_else(|| "invalid scalar".into())
        };
        let mapped: String = cols
            .next()
            .ok_or("no folding")?
            .split_whitespace()
            .map(letter)
            .collect::<Result<_>>()?;
        write!(
            data,
            "('{}',\"{}\"),",
            letter(cp)?.escape_unicode(),
            mapped.escape_unicode()
        )?;
    }
    data.push_str("];");
    Ok(data)
}

fn main() -> Result<()> {
    let dir = PathBuf::from(env::var("OUT_DIR")?);
    fs::write(dir.join("wire.rs"), wire()?)?;
    fs::write(dir.join("fold.rs"), folds()?)?;
    // Cargo build scripts communicate build inputs on stdout.
    for file in [API, FOLDS] {
        writeln!(std::io::stdout(), "cargo::rerun-if-changed={file}")?;
    }
    Ok(())
}
