//! Scaffolding shared by `init` and `migrate`.
//!
//! Everything creates new files only, except `--merge-config`, which adds a
//! missing `plugins.delta-update` section to `tauri.conf.json` and keeps the
//! original as `.bak`.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde_json::Value;

/// Editor schema for `plugins.delta-update`, embedded so `init`/`migrate` can
/// drop it next to `tauri.conf.json` without shipping loose files. A test keeps
/// it byte-identical to `docs/reference/config.schema.json`.
const CONFIG_SCHEMA: &str = include_str!("../assets/config.schema.json");

/// Write `src-tauri/delta-update.schema.json` unless it already exists.
pub(crate) fn write_schema(dir: &Path, quiet: bool) -> anyhow::Result<bool> {
    let src_tauri = dir.join("src-tauri");
    if !src_tauri.is_dir() {
        anyhow::bail!(
            "--write requires {}; run it from a Tauri project root",
            src_tauri.display()
        );
    }
    write_new_file(
        &src_tauri.join("delta-update.schema.json"),
        CONFIG_SCHEMA,
        quiet,
    )
}

/// Write `src-tauri/capabilities/delta-update.json` unless it already exists.
///
/// Returns `true` when a file was written. The identifier must be unique, so it
/// is forced to `delta-update` regardless of the caller's template.
pub(crate) fn write_capability(
    dir: &Path,
    permissions: &Value,
    quiet: bool,
) -> anyhow::Result<bool> {
    let src_tauri = dir.join("src-tauri");
    if !src_tauri.is_dir() {
        anyhow::bail!(
            "--write requires {}; run it from a Tauri project root",
            src_tauri.display()
        );
    }
    let capabilities_dir = src_tauri.join("capabilities");
    std::fs::create_dir_all(&capabilities_dir)
        .with_context(|| format!("create {}", capabilities_dir.display()))?;
    let path = capabilities_dir.join("delta-update.json");
    if path.exists() {
        if !quiet {
            println!("已存在 {}，未覆盖。", path.display());
        }
        return Ok(false);
    }
    let mut capability = permissions.clone();
    capability["identifier"] = Value::String("delta-update".into());
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&capability).context("serialize capability")?,
    )
    .with_context(|| format!("write {}", path.display()))?;
    if !quiet {
        println!("已写入 {}", path.display());
    }
    Ok(true)
}

/// The endpoint `init` writes when the developer has not chosen a bucket yet.
/// A shipped binary with this value can never receive updates, so `doctor`
/// rejects it by default (opt out with `--allow-placeholder`).
pub const PLACEHOLDER_ENDPOINT: &str =
    "https://your-bucket.cos.ap-guangzhou.myqcloud.com/manifests/latest.json";

/// Detect placeholder/incomplete endpoints that would produce a permanently
/// offline app. Checks the exact `init` placeholder plus common host/Label
/// sentinels, case-insensitively, so hand-edited placeholders are caught too.
pub fn is_placeholder_endpoint(endpoint: &str) -> bool {
    let lower = endpoint.trim().to_ascii_lowercase();
    if lower == PLACEHOLDER_ENDPOINT.to_ascii_lowercase() {
        return true;
    }
    let Ok(url) = url::Url::parse(&lower) else {
        return false;
    };
    let host = url.host_str().unwrap_or("");
    // `example.com` is intentionally NOT flagged: docs and existing tests use
    // it as a stand-in for a real endpoint. Only unmistakable sentinels count.
    host.starts_with("your-bucket")
        || host.starts_with("changeme")
        || host.contains("placeholder")
        || lower.contains("your-bucket")
}

/// Find the Tauri config file under a project root.
pub fn find_tauri_config(dir: &Path) -> anyhow::Result<PathBuf> {
    ["src-tauri/tauri.conf.json", "tauri.conf.json"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
        .with_context(|| {
            format!(
                "tauri.conf.json not found under {} (pass --dir <project root>)",
                dir.display()
            )
        })
}

/// Merge `plugins.delta-update` into `src-tauri/tauri.conf.json`.
///
/// Only fills in a missing section: an existing section is left untouched, so
/// hand-edited keys are never clobbered. The first rewrite keeps a `.bak` copy
/// of the original file. Key order may change because `serde_json` re-serializes
/// the document; values are preserved.
pub(crate) fn merge_plugin_config(dir: &Path, config: &Value, quiet: bool) -> anyhow::Result<bool> {
    let json5 = ["src-tauri/tauri.conf.json5", "tauri.conf.json5"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file());
    if let Some(path) = json5 {
        anyhow::bail!(
            "检测到 {}：--merge-config 只支持 JSON 配置，请手动把 plugins.delta-update 合并进去",
            path.display()
        );
    }
    let path = ["src-tauri/tauri.conf.json", "tauri.conf.json"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
        .with_context(|| {
            format!(
                "tauri.conf.json not found under {}; pass --dir <project root>",
                dir.display()
            )
        })?;
    let raw = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
    let mut value: Value = serde_json::from_slice(&raw)
        .with_context(|| format!("parse {} as JSON", path.display()))?;
    let section = config
        .get("plugins")
        .and_then(|plugins| plugins.get("delta-update"))
        .cloned()
        .context("internal: generated config has no plugins.delta-update")?;

    let plugins = value
        .as_object_mut()
        .with_context(|| format!("{} must be a JSON object", path.display()))?
        .entry("plugins")
        .or_insert_with(|| Value::Object(Default::default()));
    let plugins = plugins
        .as_object_mut()
        .with_context(|| format!("plugins in {} must be an object", path.display()))?;
    if plugins.contains_key("delta-update") {
        if !quiet {
            println!("{} 已有 plugins.delta-update，未修改。", path.display());
        }
        return Ok(false);
    }
    plugins.insert("delta-update".into(), section);

    let backup = path.with_extension("json.bak");
    if !backup.exists() {
        std::fs::write(&backup, &raw).with_context(|| format!("write {}", backup.display()))?;
    }
    let mut bytes = serde_json::to_vec_pretty(&value).context("serialize tauri.conf.json")?;
    bytes.push(b'\n');
    write_atomic(&path, &bytes).with_context(|| format!("write {}", path.display()))?;
    if !quiet {
        println!(
            "已合并 plugins.delta-update 到 {}（原文件备份：{}）",
            path.display(),
            backup.display()
        );
    }
    Ok(true)
}

/// Replace `path` without ever exposing a truncated file: write a sibling
/// temporary file first, then rename over the target.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// Write a file unless it exists; user edits are never clobbered.
pub(crate) fn write_new_file(path: &Path, contents: &str, quiet: bool) -> anyhow::Result<bool> {
    if path.exists() {
        if !quiet {
            println!("已存在 {}，未覆盖。", path.display());
        }
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    std::fs::write(path, contents).with_context(|| format!("write {}", path.display()))?;
    if !quiet {
        println!("已写入 {}", path.display());
    }
    Ok(true)
}
