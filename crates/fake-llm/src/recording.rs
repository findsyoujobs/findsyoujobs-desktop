use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::reply::Reply;

const KEPT_HEADERS: [&str; 5] = [
    "content-type",
    "retry-after",
    "x-generation-id",
    "request-id",
    "x-request-id",
];
const ID_HEADERS: [&str; 3] = ["x-generation-id", "request-id", "x-request-id"];
const ID_FIELDS: [&str; 3] = ["id", "user_id", "request_id"];

/// 1 request to a provider and the reply it gave, as a file of `fixtures/llm/recorded`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recording {
    pub source: String,
    pub url: String,
    pub request: Value,
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<String>,
}

/// The folder of this repository's recordings.
pub fn recorded_folder() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/llm/recorded").into()
}

/// The hash that names a request, the same for any order of its fields.
pub(crate) fn sha256_of(mut request: Value) -> String {
    request.sort_all_objects();
    let digest = Sha256::digest(request.to_string());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Recording {
    /// Keeps the headers that the app reads, and puts `redacted-<n>` in place of each id.
    pub fn of(
        url: &str,
        request: Value,
        status: u16,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Self {
        let mut headers: BTreeMap<String, String> = headers
            .iter()
            .map(|(name, value)| (name.to_lowercase(), (*value).to_owned()))
            .filter(|(name, _)| KEPT_HEADERS.contains(&name.as_str()))
            .collect();
        let mut ids = Vec::new();
        for name in ID_HEADERS {
            ids.extend(headers.get(name).cloned());
        }
        let mut body: Vec<String> = body.split_inclusive("\n\n").map(str::to_owned).collect();
        for line in body.iter().flat_map(|event| event.lines()) {
            let json = line.strip_prefix("data: ").unwrap_or(line);
            if let Ok(json) = serde_json::from_str(json) {
                collect_ids(&json, &mut ids);
            }
        }
        let mut seen: Vec<String> = Vec::new();
        for id in ids {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id.clone());
            let redacted = format!("redacted-{}", seen.len());
            for text in headers.values_mut().chain(&mut body) {
                *text = text.replace(&id, &redacted);
            }
        }
        Self {
            source: format!("recorded from {url}"),
            url: url.to_owned(),
            request,
            status,
            headers,
            body,
        }
    }

    pub(crate) fn all_in(folder: &Path) -> io::Result<HashMap<String, Self>> {
        let mut recordings = HashMap::new();
        for entry in fs::read_dir(folder)? {
            let recording: Self = serde_json::from_slice(&fs::read(entry?.path())?)?;
            recordings.insert(sha256_of(recording.request.clone()), recording);
        }
        Ok(recordings)
    }

    pub(crate) fn reply(&self) -> Reply {
        let headers: Vec<(&str, &str)> = self
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        self.body
            .iter()
            .fold(Reply::new(self.status, &headers), |reply, piece| {
                reply.chunk(piece)
            })
    }
}

fn collect_ids(value: &Value, ids: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                match value {
                    Value::String(id) if ID_FIELDS.contains(&name.as_str()) => ids.push(id.clone()),
                    value => collect_ids(value, ids),
                }
            }
        }
        Value::Array(values) => values.iter().for_each(|value| collect_ids(value, ids)),
        _ => {}
    }
}
