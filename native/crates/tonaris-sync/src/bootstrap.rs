//! Stream the top-level arrays, validating one typed row at a time.
use crate::store::insert;
use anyhow::Result;
use rusqlite::Connection;
use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Value, json};
use std::{
    fmt,
    io::{BufReader, Read},
};
use tonaris_core::wire::Entity;

pub const GROUPS: &[(&str, &str)] = &[
    ("albums", "album"),
    ("containers", "container"),
    ("memberships", "membership"),
    ("fields", "field"),
    ("fieldValues", "fieldValue"),
    ("links", "link"),
    ("views", "view"),
    ("positions", "position"),
    ("trashUnits", "trashUnit"),
    ("references", "reference"),
];

struct Reader<'a> {
    db: &'a Connection,
    account: &'a str,
}
struct Group<'a> {
    reader: &'a Reader<'a>,
    kind: &'a str,
}

impl Reader<'_> {
    fn put<E: de::Error>(&self, kind: &str, row: &Value) -> Result<(), E> {
        if !row.is_object() {
            return Err(E::custom("expected object"));
        }
        let _: Entity =
            serde_json::from_value(json!({"entity":kind,"data":row})).map_err(E::custom)?;
        insert(self.db, kind, row, self.account).map_err(E::custom)
    }
}

impl<'de> DeserializeSeed<'de> for Group<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for Group<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a collection of records")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        while let Some(row) = items.next_element()? {
            self.reader.put(self.kind, &row)?;
        }
        Ok(())
    }
}
impl<'de> Visitor<'de> for Reader<'_> {
    type Value = u64;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bootstrap snapshot")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<u64, A::Error> {
        let mut seq = None;
        let mut seen = std::collections::HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                return Err(de::Error::custom("duplicate bootstrap key"));
            }
            match key.as_str() {
                "seq" => seq = Some(map.next_value()?),
                "defaults" => self.put("defaults", &map.next_value()?)?,
                _ => {
                    if let Some((_, kind)) = GROUPS.iter().find(|(k, _)| *k == key) {
                        map.next_value_seed(Group {
                            reader: &self,
                            kind,
                        })?;
                    } else {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
            }
        }
        if !seen.contains("defaults") || GROUPS.iter().any(|(key, _)| !seen.contains(*key)) {
            return Err(de::Error::custom("incomplete bootstrap"));
        }
        seq.ok_or_else(|| de::Error::missing_field("seq"))
    }
}
pub fn ingest(db: &Connection, account: &str, reader: impl Read) -> Result<u64> {
    let mut d = serde_json::Deserializer::from_reader(BufReader::new(reader));
    let seq = d.deserialize_map(Reader { db, account })?;
    d.end()?;
    Ok(seq)
}
