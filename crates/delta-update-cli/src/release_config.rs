//! Optional JSON configuration for `delta-update release`.
//!
//! Long release invocations break easily under Windows `spawn`/shell quoting.
//! A config file keeps CI and local scripts clean. Semantics: **explicit CLI
//! flags always win**; the file only supplies values the command line omitted.
//! We detect "explicit" by scanning the real process arguments, so a flag whose
//! value happens to equal the clap default is still honored.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::PathBuf;

use anyhow::{bail, Context};
use serde::Deserialize;

use crate::cli::ReleaseArgs;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ReleaseConfigFile {
    pub to: Option<PathBuf>,
    pub version: Option<String>,
    pub bucket: Option<String>,
    pub key: Option<PathBuf>,
    #[serde(default)]
    pub additional_signing_keys: Vec<PathBuf>,
    pub from: Option<PathBuf>,
    pub from_version: Option<String>,
    #[serde(default)]
    pub baselines: Vec<String>,
    pub initial: Option<bool>,
    pub rollback: Option<bool>,
    pub channel: Option<String>,
    pub notes_file: Option<PathBuf>,
    pub mandatory: Option<bool>,
    pub min_supported: Option<String>,
    pub region: Option<String>,
    pub prefix: Option<String>,
    pub dry_run: Option<bool>,
    pub require_delta: Option<bool>,
    pub delta_max_ratio: Option<f64>,
    pub patch_max_file_size: Option<u64>,
    pub verify: Option<bool>,
    pub self_test: Option<bool>,
    pub pipeline: Option<bool>,
    pub report: Option<PathBuf>,
    pub watch: Option<u64>,
    pub interval: Option<u64>,
    pub jobs: Option<usize>,
    pub verbose: Option<bool>,
}

/// Sentinel injected by the CLI binary so clap's required flags are satisfied
/// when `--config` supplies them. Treated as "not explicitly set".
pub const FROM_CONFIG_SENTINEL: &str = "__delta_update_from_config__";

fn is_from_config_str(value: &str) -> bool {
    value == FROM_CONFIG_SENTINEL
}

fn is_from_config_path(value: &std::path::Path) -> bool {
    value.as_os_str() == OsStr::new(FROM_CONFIG_SENTINEL)
}

/// Long flags explicitly present on the command line (both `--x value` and
/// `--x=value`). Short aliases are not used by `release`.
fn explicit_flags() -> HashSet<String> {
    std::env::args_os()
        .skip(1)
        .filter_map(|arg| {
            let text = arg.to_string_lossy();
            let flag = text.strip_prefix("--")?;
            let name = flag.split('=').next()?;
            if name.is_empty() {
                None
            } else {
                Some(name.to_string())
            }
        })
        .collect()
}

/// Merge `args.config` into `args`. Call this once before any other logic.
/// After merging, the four required fields must be present (from file or CLI).
pub fn apply(args: &mut ReleaseArgs) -> anyhow::Result<()> {
    let Some(path) = args.config.clone() else {
        check_required(args)?;
        return Ok(());
    };
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("read release config {}", path.display()))?;
    let file: ReleaseConfigFile = serde_json::from_str(&raw)
        .with_context(|| format!("parse release config {} (snake_case keys)", path.display()))?;
    let given = explicit_flags();

    macro_rules! take {
        ($field:ident, $cli:expr) => {
            if !given.contains(stringify!($field)) {
                if let Some(value) = file.$field {
                    $cli = value;
                }
            }
        };
    }
    // Required fields may carry the sentinel injected by main.rs; treat that
    // as "not explicitly set" so the config file can fill it.
    macro_rules! take_required_str {
        ($field:ident, $cli:expr) => {
            if !given.contains(stringify!($field)) || is_from_config_str(&$cli) {
                if let Some(value) = file.$field {
                    $cli = value;
                }
            }
        };
    }
    macro_rules! take_required_path {
        ($field:ident, $cli:expr) => {
            if !given.contains(stringify!($field)) || is_from_config_path(&$cli) {
                if let Some(value) = file.$field {
                    $cli = value;
                }
            }
        };
    }
    macro_rules! take_opt {
        ($field:ident, $cli:expr) => {
            if !given.contains(stringify!($field)) {
                if file.$field.is_some() {
                    $cli = file.$field;
                }
            }
        };
    }
    // Vector fields: merge only when the CLI did not provide the flag at all.
    if !given.contains("additional_signing_keys") {
        args.additional_signing_keys = file.additional_signing_keys;
    }
    if !given.contains("baselines") {
        args.baselines = file.baselines;
    }
    take_required_path!(to, args.to);
    take_required_str!(version, args.version);
    take_required_str!(bucket, args.bucket);
    take_required_path!(key, args.key);
    take_opt!(from, args.from);
    take_opt!(from_version, args.from_version);
    take!(initial, args.initial);
    take!(rollback, args.rollback);
    take!(channel, args.channel);
    take_opt!(notes_file, args.notes_file);
    take!(mandatory, args.mandatory);
    take_opt!(min_supported, args.min_supported);
    take_opt!(region, args.region);
    take_opt!(prefix, args.prefix);
    take!(dry_run, args.dry_run);
    take!(require_delta, args.require_delta);
    take!(delta_max_ratio, args.delta_max_ratio);
    take!(patch_max_file_size, args.patch_max_file_size);
    take!(verify, args.verify);
    take!(self_test, args.self_test);
    take!(pipeline, args.pipeline);
    take!(report, args.report);
    take_opt!(watch, args.watch);
    take!(interval, args.interval);
    take_opt!(jobs, args.jobs);
    take!(verbose, args.verbose);

    check_required(args)?;
    Ok(())
}

fn check_required(args: &ReleaseArgs) -> anyhow::Result<()> {
    let mut missing = Vec::new();
    if args.to.as_os_str().is_empty() || is_from_config_path(&args.to) {
        missing.push("to");
    }
    if args.version.trim().is_empty() || is_from_config_str(&args.version) {
        missing.push("version");
    }
    if args.bucket.trim().is_empty() || is_from_config_str(&args.bucket) {
        missing.push("bucket");
    }
    if args.key.as_os_str().is_empty() || is_from_config_path(&args.key) {
        missing.push("key");
    }
    if !missing.is_empty() {
        bail!(
            "missing required release parameter(s): {} (pass as CLI flags or in --config)",
            missing.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_args() -> ReleaseArgs {
        ReleaseArgs {
            config: None,
            json: false,
            to: PathBuf::new(),
            version: String::new(),
            bucket: String::new(),
            key: PathBuf::new(),
            additional_signing_keys: vec![],
            from: None,
            from_version: None,
            baselines: vec![],
            initial: false,
            rollback: false,
            channel: "stable".into(),
            notes_file: None,
            mandatory: false,
            min_supported: None,
            region: None,
            prefix: None,
            dry_run: false,
            require_delta: false,
            delta_max_ratio: 0.60,
            patch_max_file_size: 64 * 1024 * 1024,
            verify: false,
            self_test: false,
            pipeline: false,
            report: "release-report.json".into(),
            watch: None,
            interval: 60,
            jobs: None,
            verbose: false,
        }
    }

    #[test]
    fn file_supplies_all_required_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("release.json");
        std::fs::write(
            &path,
            r#"{
            "to": "dist/2.1.0", "version": "2.1.0", "bucket": "./channel",
            "key": "release.key", "from": "dist/2.0.0", "from_version": "2.0.0",
            "pipeline": true, "report": "reports/2.1.0.json"
        }"#,
        )
        .unwrap();
        let mut args = base_args();
        args.config = Some(path);
        // No CLI flags in the test process, so everything comes from the file.
        apply(&mut args).unwrap();
        assert_eq!(args.version, "2.1.0");
        assert_eq!(args.bucket, "./channel");
        assert!(args.pipeline);
        assert_eq!(args.report, PathBuf::from("reports/2.1.0.json"));
        assert_eq!(args.from_version.as_deref(), Some("2.0.0"));
    }

    #[test]
    fn rejects_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        std::fs::write(&path, r#"{"to":"x","typo":1}"#).unwrap();
        let mut args = base_args();
        args.config = Some(path);
        assert!(apply(&mut args).is_err());
    }
}
