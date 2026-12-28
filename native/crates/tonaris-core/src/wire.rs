//! Typed messages derived from the committed API document by build.rs.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

// A missing patch field leaves the original alone. An explicit null clears it.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

macro_rules! open_enum {
    ($name:ident { $($item:ident => $text:literal,)* }) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(from = "String", into = "String")]
        pub enum $name {
            $($item,)*
            Unknown(String),
        }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$item,)*];
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$item => $text,)*
                    Self::Unknown(text) => text,
                }
            }
        }
        impl From<String> for $name {
            fn from(s: String) -> Self {
                match s.as_str() {
                    $($text => Self::$item,)*
                    _ => Self::Unknown(s),
                }
            }
        }
        impl From<$name> for String {
            fn from(v: $name) -> Self {
                v.as_str().to_owned()
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/wire.rs"));

impl Problem {
    pub const fn local_code(&self) -> &ErrorCode {
        match &self.code {
            ErrorCode::Unknown(_) => &ErrorCode::InternalError,
            code => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldContent {
    Text(String),
    Flag(bool),
    Choices(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mutation {
    #[serde(rename = "mutationId")]
    pub mutation_id: String,
    #[serde(flatten)]
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchItem {
    #[serde(flatten)]
    pub mutation: Mutation,
    #[serde(default, rename = "dependsOn", skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    #[serde(rename = "batchId")]
    pub batch_id: String,
    pub items: Vec<BatchItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Sharing {
    Known(KnownSharing),
    Unknown(Value),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Outcome {
    Known(KnownOutcome),
    Unknown(Value),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub seq: u64,
    pub id: String,
    pub op: Operation,
    pub mutation_id: Option<String>,
    #[serde(flatten)]
    pub entity: Entity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entity {
    Known(Record),
    Unknown {
        #[serde(deserialize_with = "unknown_entity")]
        entity: String,
        data: Value,
    },
}

// A broken known record must not become a successful, ignored stream change.
fn unknown_entity<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let name = String::deserialize(d)?;
    if ENTITY_NAMES.contains(&name.as_str()) {
        return Err(serde::de::Error::custom("invalid record for known entity"));
    }
    Ok(name)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entity", content = "data", rename_all = "camelCase")]
pub enum Record {
    Album(Option<Album>),
    Container(Option<Container>),
    Membership(Option<Membership>),
    Link(Option<Link>),
    Field(Option<Field>),
    FieldValue(Option<FieldValue>),
    View(Option<View>),
    Position(Option<Position>),
    TrashUnit(Option<TrashUnit>),
    Reference(Option<Reference>),
    Defaults(Defaults),
}
