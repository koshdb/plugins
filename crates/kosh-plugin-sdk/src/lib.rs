#![forbid(unsafe_code)]
//! A data-only SQL completion provider and a bounded, synchronous stdio protocol.
//! A pack contains text for review by an editor. It never executes SQL.

mod protocol;
pub use protocol::{MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, PROTOCOL_VERSION, Request, serve};

use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt};

pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_RESULTS: usize = 16;
const MAX_TRIGGER_BYTES: usize = 64;

/// Fields match the desktop dialect pack schema.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Snippet {
    pub dialect: String,
    pub trigger: String,
    pub label: String,
    pub body: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    DialectPack,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    version: String,
    author: String,
    description: String,
    #[serde(rename = "kind")]
    _kind: Kind,
    enabled: bool,
    snippets: Vec<Snippet>,
}

/// Construct through [SnippetPack::parse] to validate the entire pack once.
pub struct SnippetPack(Manifest);

/// Report a field or limit without including any of the input text.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidPack(&'static str);

impl fmt::Display for InvalidPack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for InvalidPack {}

fn plain(s: &str, limit: usize) -> bool {
    !s.trim().is_empty() && s.len() <= limit && !s.chars().any(char::is_control)
}

fn valid_prefix(s: &str) -> bool {
    s.len() <= MAX_TRIGGER_BYTES && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

impl SnippetPack {
    /// Parse a UTF-8 extension.toml. Reject executable hooks and unknown fields.
    pub fn parse(source: &str) -> Result<Self, InvalidPack> {
        if source.len() > MAX_MANIFEST_BYTES {
            return Err(InvalidPack("Manifest exceeds 64 KiB"));
        }
        let pack: Manifest =
            toml::from_str(source).map_err(|_| InvalidPack("Expected a SQL dialect pack"))?;
        if pack.id.len() > 64
            || !pack.id.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            })
        {
            return Err(InvalidPack("Invalid pack ID"));
        }
        if !plain(&pack.name, 120) || !plain(&pack.author, 120) || !plain(&pack.description, 512) {
            return Err(InvalidPack("Invalid pack metadata"));
        }
        if pack.version.len() > 64 || semver::Version::parse(&pack.version).is_err() {
            return Err(InvalidPack("Expected a semantic version"));
        }
        if !(1..=64).contains(&pack.snippets.len()) {
            return Err(InvalidPack("Expected 1 to 64 snippets"));
        }
        let mut seen = HashSet::new();
        for snippet in &pack.snippets {
            if snippet.dialect != "sql"
                || snippet.trigger.is_empty()
                || !valid_prefix(&snippet.trigger)
                || !seen.insert(snippet.trigger.to_ascii_lowercase())
            {
                return Err(InvalidPack("Expected unique SQL triggers"));
            }
            if !plain(&snippet.label, 120)
                || snippet.body.trim().is_empty()
                || snippet.body.len() > 1024
                || snippet
                    .body
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
            {
                return Err(InvalidPack("Invalid snippet label or body"));
            }
        }
        Ok(Self(pack))
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }

    pub fn version(&self) -> &str {
        &self.0.version
    }

    /// Return borrowed suggestions in declaration order. Invalid prefixes match nothing.
    pub fn complete(&self, prefix: &str, limit: usize) -> Vec<&Snippet> {
        if !self.0.enabled || !valid_prefix(prefix) {
            return Vec::new();
        }
        self.0
            .snippets
            .iter()
            .filter(|snippet| {
                snippet
                    .trigger
                    .get(..prefix.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
            })
            .take(limit.min(MAX_RESULTS))
            .collect()
    }
}
