use std::collections::BTreeMap;

use anyhow::Context;
use serde::Serialize;

pub const SCHEMA: u32 = 1;
pub const MIN_CLIENT_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct ManifestFile {
    pub sha256: String,
    pub size: u64,
    pub strategy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_key: Option<String>,
    /// One patch per supported baseline. `delta_key`/`delta_size` stay the
    /// primary baseline for clients that predate this field.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deltas: Vec<ManifestDelta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManifestDelta {
    pub from_version: String,
    pub strategy: String,
    pub delta_key: String,
    pub delta_size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputManifest {
    pub schema: u32,
    pub version: String,
    pub channel: String,
    pub published_at: String,
    pub min_client_schema: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub mandatory: bool,
    pub files: BTreeMap<String, ManifestFile>,
    #[serde(skip_serializing_if = "is_false")]
    pub rollback: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_supported_version: Option<String>,
    /// Additional signatures published as `.minisig.<key_id>`; empty in the
    /// common single-key release and omitted from the JSON then.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signing_key_ids: Vec<String>,
}

pub struct ManifestInput<'a> {
    pub version: &'a str,
    pub channel: &'a str,
    pub rollback: bool,
    pub notes: Option<&'a str>,
    pub mandatory: bool,
    pub min_supported_version: Option<&'a str>,
    pub signing_key_ids: &'a [String],
    pub files: BTreeMap<String, ManifestFile>,
}

/// Build deterministic manifest bytes. The signature covers exactly these
/// bytes, so file ordering must not depend on the filesystem walk order.
/// Clients reject more than 16 baselines per file (`MAX_DELTAS_PER_FILE`).
/// Catch it at publish time so we never sign a manifest clients refuse.
pub const MAX_DELTAS_PER_FILE: usize = 16;

pub fn build(input: ManifestInput<'_>) -> anyhow::Result<Vec<u8>> {
    for (path, file) in &input.files {
        if file.deltas.len() > MAX_DELTAS_PER_FILE {
            anyhow::bail!(
                "file `{path}` has {} baselines; clients accept at most {MAX_DELTAS_PER_FILE} (drop old --baseline entries)",
                file.deltas.len()
            );
        }
        let mut versions = std::collections::BTreeSet::new();
        for delta in &file.deltas {
            if !versions.insert(&delta.from_version) {
                anyhow::bail!(
                    "file `{path}` declares baseline {} twice",
                    delta.from_version
                );
            }
        }
    }
    let manifest = OutputManifest {
        schema: SCHEMA,
        version: input.version.to_string(),
        channel: input.channel.to_string(),
        published_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        min_client_schema: MIN_CLIENT_SCHEMA,
        notes: input.notes.map(str::to_string),
        mandatory: input.mandatory,
        files: input.files,
        rollback: input.rollback,
        min_supported_version: input.min_supported_version.map(str::to_string),
        signing_key_ids: input.signing_key_ids.to_vec(),
    };
    serde_json::to_vec_pretty(&manifest).context("serialize manifest")
}

pub fn version_key(prefix: &str, version: &str) -> String {
    prefixed(prefix, &format!("manifests/{version}.json"))
}

pub fn latest_key(prefix: &str) -> String {
    prefixed(prefix, "manifests/latest.json")
}

/// Single-object form of `latest.json` plus its signature. New clients read
/// this first, so they never see a manifest with the other version's
/// signature.
pub fn envelope_key(prefix: &str) -> String {
    prefixed(prefix, "manifests/latest.envelope.json")
}

/// Advisory inventory of the release. Never read by clients.
pub fn sbom_key(prefix: &str, version: &str) -> String {
    prefixed(prefix, &format!("manifests/{version}.sbom.json"))
}

pub fn signature_key(manifest_key: &str) -> String {
    format!("{manifest_key}.minisig")
}

pub fn prefixed(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}/{key}")
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_deterministic_and_omits_rollback_false() {
        let mut files = BTreeMap::new();
        files.insert(
            "b.txt".to_string(),
            ManifestFile {
                sha256: "b".repeat(64),
                size: 2,
                strategy: "full".into(),
                delta_key: None,
                delta_size: None,
                full_key: Some("artifacts/full/1.0.0/b.txt".into()),
                deltas: Vec::new(),
            },
        );
        files.insert(
            "a.txt".to_string(),
            ManifestFile {
                sha256: "a".repeat(64),
                size: 1,
                strategy: "full".into(),
                delta_key: None,
                delta_size: None,
                full_key: None,
                deltas: Vec::new(),
            },
        );
        let first = build(ManifestInput {
            version: "1.0.0",
            channel: "stable",
            rollback: false,
            notes: None,
            mandatory: false,
            min_supported_version: None,
            signing_key_ids: &[],
            files,
        })
        .unwrap();
        let text = String::from_utf8(first).unwrap();
        assert!(!text.contains("rollback"));
        assert!(!text.contains("mandatory"));
        assert!(!text.contains("min_supported_version"));
        assert!(text.find("a.txt").unwrap() < text.find("b.txt").unwrap());
    }
}
