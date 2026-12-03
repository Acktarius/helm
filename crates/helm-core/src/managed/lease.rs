use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Read};
use std::path::Path;

use chrono::{DateTime, Utc};
use helm_platform::fs_no_follow::{self, OpenError};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::value::{to_raw_value, RawValue};

pub const FILE_NAME: &str = ".helm-lease.json";
pub const MAX_BYTES: usize = 16 * 1024;
const SCHEMA: &str = "helm.lease/v1";

#[derive(Debug, thiserror::Error)]
pub enum LeaseError {
    #[error("lease exceeds 16 KiB")]
    TooLarge,
    #[error("unsupported-version: {0}")]
    Version(String),
    #[error("invalid lease JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid lease field {0:?}: {1}")]
    Field(&'static str, &'static str),
    #[error("{0}")]
    Read(String),
}

#[derive(Debug)]
pub struct Lease {
    fields: RawFields,
    pub kind: String,
    pub producer: String,
    pub created: DateTime<Utc>,
    pub retain_until: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub path: Option<String>,
    pub pin: bool,
}

impl Lease {
    pub fn parse(bytes: &[u8]) -> Result<Self, LeaseError> {
        if bytes.len() > MAX_BYTES {
            return Err(LeaseError::TooLarge);
        }
        // Check nested objects separately so extension values can retain
        // their original JSON, including integer and decimal precision.
        serde_json::from_slice::<Unique>(bytes)?;
        Self::from_fields(serde_json::from_slice(bytes)?)
    }

    fn from_fields(fields: RawFields) -> Result<Self, LeaseError> {
        let schema = required_string(&fields, "schema")?;
        if schema != SCHEMA {
            return Err(LeaseError::Version(schema));
        }
        let parse_date = |name| -> Result<Option<DateTime<Utc>>, LeaseError> {
            field::<String>(&fields, name, "expected an RFC 3339 timestamp")?
                .map(|s| {
                    DateTime::parse_from_rfc3339(&s)
                        .map(|date| date.with_timezone(&Utc))
                        .map_err(|_| LeaseError::Field(name, "expected an RFC 3339 timestamp"))
                })
                .transpose()
        };
        field::<u32>(&fields, "pid", "expected a process ID")?;
        field::<String>(&fields, "session", "expected a string")?;
        parse_date("pidStarted")?;
        if fields
            .get("ended")
            .is_some_and(|value| value.get() != "null")
        {
            parse_date("ended")?;
        }
        Ok(Self {
            kind: required_string(&fields, "kind")?,
            producer: required_string(&fields, "producer")?,
            created: parse_date("created")?.ok_or(LeaseError::Field("created", "required"))?,
            retain_until: parse_date("retainUntil")?,
            reason: field(&fields, "reason", "expected a string")?,
            path: field(&fields, "path", "expected a string")?,
            pin: field(&fields, "pin", "expected a boolean")?.unwrap_or_default(),
            fields,
        })
    }

    pub fn for_folder(
        previous: Option<Self>,
        kind: String,
        reason: Option<String>,
        path: String,
        now: DateTime<Utc>,
    ) -> Result<Self, LeaseError> {
        let mut fields = previous.map_or_else(BTreeMap::new, |lease| lease.fields);
        fields.insert("schema".into(), to_raw_value(SCHEMA)?);
        fields.insert("kind".into(), to_raw_value(&kind)?);
        fields
            .entry("created".into())
            .or_insert(to_raw_value(&now.to_rfc3339())?);
        fields
            .entry("producer".into())
            .or_insert(to_raw_value("helm-cli")?);
        fields.insert("path".into(), to_raw_value(&path)?);
        if let Some(reason) = reason {
            fields.insert("reason".into(), to_raw_value(&reason)?);
        }
        Self::from_fields(fields)
    }

    pub fn encode(&self) -> Result<Vec<u8>, LeaseError> {
        let bytes = serde_json::to_vec(&self.fields)?;
        if bytes.len() > MAX_BYTES {
            return Err(LeaseError::TooLarge);
        }
        Ok(bytes)
    }
}

pub fn read_disk(path: &Path) -> Result<Option<Lease>, LeaseError> {
    let file = match fs_no_follow::open_regular_file(path) {
        Ok(file) => file,
        Err(OpenError::Io(error)) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(LeaseError::Read(error.to_string())),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| LeaseError::Read(error.to_string()))?;
    Lease::parse(&bytes).map(Some)
}

type RawFields = BTreeMap<String, Box<RawValue>>;

fn required_string(fields: &RawFields, key: &'static str) -> Result<String, LeaseError> {
    field::<String>(fields, key, "expected a string")?
        .filter(|value| !value.trim().is_empty())
        .ok_or(LeaseError::Field(key, "a nonempty string is required"))
}

fn field<T: serde::de::DeserializeOwned>(
    fields: &RawFields,
    key: &'static str,
    problem: &'static str,
) -> Result<Option<T>, LeaseError> {
    fields
        .get(key)
        .map(|value| serde_json::from_str(value.get()).map_err(|_| LeaseError::Field(key, problem)))
        .transpose()
}

/// Decode the entire JSON object before interpreting versioned fields so
/// duplicate keys are detected even inside an extension we do not understand.
struct Unique;

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_any(UniqueVisitor)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = Unique;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON without duplicate keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut source: A) -> Result<Unique, A::Error> {
        let mut seen = BTreeSet::new();
        while let Some((key, Unique)) = source.next_entry::<String, Unique>()? {
            if seen.contains(&key) {
                return Err(de::Error::custom(format!("duplicate key {key:?}")));
            }
            seen.insert(key);
        }
        Ok(Unique)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut source: A) -> Result<Unique, A::Error> {
        while source.next_element::<Unique>()?.is_some() {}
        Ok(Unique)
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Unique, E> {
        Ok(Unique)
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Unique, E> {
        Ok(Unique)
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Unique, E> {
        Ok(Unique)
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Unique, E> {
        Ok(Unique)
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<Unique, E> {
        Ok(Unique)
    }
    fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
        Ok(Unique)
    }
}
