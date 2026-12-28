//! Typed messages derived from the committed API document by build.rs.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

// A missing patch field leaves the original alone. An explicit null clears it.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

// Serde otherwise treats an absent Option field as an explicit null.
fn required_nullable<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

macro_rules! records {
    ($($kind:ident($ty:ty) => $tag:literal,)*) => {
        #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
        #[serde(tag = "entity", content = "data")]
        pub enum Record {
            $(#[serde(rename = $tag)] $kind($ty),)*
        }

        impl TryFrom<Payload> for Entity {
            type Error = serde_json::Error;

            fn try_from(Payload {entity, data}: Payload) -> Result<Self, Self::Error> {
                match entity.as_str() {
                    $($tag => serde_json::from_value(data).map(Record::$kind).map(Self::Known),)*
                    _ => Ok(Self::Unknown {entity, data}),
                }
            }
        }
    };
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

impl ErrorCode {
    pub const fn local_code(&self) -> &Self {
        match self {
            Self::Unknown(_) => &Self::InternalError,
            code => code,
        }
    }
}

impl Problem {
    pub const fn local_code(&self) -> &ErrorCode {
        self.code.local_code()
    }
}

impl KnownOutcomeFailed {
    pub const fn local_code(&self) -> &ErrorCode {
        self.code.local_code()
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
    #[serde(deserialize_with = "required_nullable")]
    pub mutation_id: Option<String>,
    #[serde(flatten)]
    pub entity: Entity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, try_from = "Payload")]
pub enum Entity {
    Known(Record),
    Unknown { entity: String, data: Value },
}

#[derive(Deserialize)]
struct Payload {
    entity: String,
    data: Value,
}
