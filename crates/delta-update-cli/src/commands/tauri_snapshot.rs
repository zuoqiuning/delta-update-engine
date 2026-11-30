//! `tauri-snapshot`: build a release tree that is isomorphic to the install dir.
//!
//! The single most common integration mistake is pointing `release --to` at
//! `target/release`: that directory holds thousands of build artifacts, while
//! an NSIS install contains only the main exe plus declared resources and
//! sidecars. Manifest paths must match the installed layout byte-for-byte or
//! the updater replaces the wrong file (or leaves a stale exe behind).
//!
//! This command reads the authoritative declaration in `tauri.conf.json`
//! (`bundle.mainBinaryName`, `bundle.resources`, `bundle.externalBin`) and
//! materializes exactly those files into a clean snapshot directory.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};

use crate::cli::TauriSnapshotArgs;
use crate::output;

#[derive(Debug, Clone)]
struct SnapshotFile {
    /// Relative path in the installed tree (and thus in the manifest).
    relative: String,
    /// Source file in the build output tree.
    source: PathBuf,
    /// Where the declaration came from, for diagnostics.
    origin: &'static str,
}

fn find_config(dir: &Path) -> anyhow::Result<PathBuf> {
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

fn json_string(value: &serde_json::Value, path: &[&str]) -> Option<String> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    current.as_str().map(str::to_string)
}

/// Resolve the main binary name. Tauri uses `bundle.mainBinaryName`, else
/// `productName`. Both may contain spaces on Windows; the on-disk file keeps
/// them, so we use the name verbatim and verify the .exe exists.
fn main_binary_name(
    config: &serde_json::Value,
    override_name: Option<&str>,
) -> anyhow::Result<String> {
    let name = override_name
        .map(str::to_string)
        .or_else(|| json_string(config, &["bundle", "mainBinaryName"]))
        .or_else(|| json_string(config, &["productName"]))
        .context("cannot determine main binary: set bundle.mainBinaryName in tauri.conf.json or pass --main-binary")?;
    if name.trim().is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        bail!("invalid main binary name `{name}`");
    }
    Ok(name)
}

fn normalize_rel(value: &str, origin: &str) -> anyhow::Result<String> {
    let value = value.trim().replace('\\', "/");
    let value = value.trim_start_matches("./").trim_end_matches('/');
    delta_update_engine::path::validate_install_path(value)
        .map(|rel| rel.to_string())
        .with_context(|| format!("invalid {origin} path `{value}`"))
}

/// Expand a resource declaration. Tauri accepts a string, an array of strings,
/// or objects `{ path, target }`. Glob `*` segments expand against the build
/// tree; `target` overrides the installed relative path.
fn collect_resources(
    config: &serde_json::Value,
    build_dir: &Path,
    files: &mut Vec<SnapshotFile>,
) -> anyhow::Result<()> {
    let Some(resources) = config.get("bundle").and_then(|b| b.get("resources")) else {
        return Ok(());
    };
    let entries: Vec<(&serde_json::Value, Option<&str>)> = match resources {
        serde_json::Value::String(_) => vec![(resources, None)],
        serde_json::Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_string() {
                    (item, None)
                } else {
                    let path = item.get("path").and_then(|p| p.as_str());
                    let target = item.get("target").and_then(|t| t.as_str());
                    (item, path.zip(target).map(|_| target.unwrap()))
                }
            })
            .collect(),
        other => bail!("bundle.resources has unsupported shape: {other}"),
    };
    for (entry, explicit_target) in entries {
        let path = entry
            .as_str()
            .or_else(|| entry.get("path").and_then(|p| p.as_str()))
            .context("resource entry has no string path")?;
        if path.contains('*') || path.contains('?') {
            expand_glob(build_dir, path, explicit_target, files)?;
        } else {
            let source = build_dir.join(path);
            if source.is_dir() {
                // A directory resource copies its whole subtree under `target`
                // (Tauri's `{ path, target }` form). Flatten to files here so
                // the snapshot/verify stages always see concrete files.
                let prefix = match explicit_target {
                    Some(target) => normalize_rel(target, "resource target")?,
                    None => normalize_rel(path, "resource")?,
                };
                collect_dir_files(&source, &prefix, files)?;
            } else if source.is_file() {
                let relative = match explicit_target {
                    Some(target) => normalize_rel(target, "resource target")?,
                    None => normalize_rel(path, "resource")?,
                };
                files.push(SnapshotFile {
                    relative,
                    source,
                    origin: "resources",
                });
            } else {
                bail!(
                    "resource not found: {} (resolved to {})",
                    path,
                    source.display()
                );
            }
        }
    }
    Ok(())
}

fn collect_dir_files(
    dir: &Path,
    prefix: &str,
    files: &mut Vec<SnapshotFile>,
) -> anyhow::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("read resource directory {}", dir.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let relative = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            collect_dir_files(&path, &relative, files)?;
        } else if path.is_file() {
            files.push(SnapshotFile {
                relative: normalize_rel(&relative, "resource")?,
                source: path,
                origin: "resources (directory)",
            });
        }
    }
    Ok(())
}

fn expand_glob(
    build_dir: &Path,
    pattern: &str,
    target_override: Option<&str>,
    files: &mut Vec<SnapshotFile>,
) -> anyhow::Result<()> {
    let pattern = pattern.replace('\\', "/");
    let segments: Vec<&str> = pattern.split('/').collect();
    let mut bases = vec![build_dir.to_path_buf()];
    for (index, segment) in segments.iter().enumerate() {
        let last = index + 1 == segments.len();
        let mut next = Vec::new();
        for base in &bases {
            if segment.contains('*') || segment.contains('?') {
                let entries = std::fs::read_dir(base).with_context(|| {
                    format!("read directory {} for glob {pattern}", base.display())
                })?;
                for entry in entries.filter_map(Result::ok) {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if glob_match(segment, &name) && (last || entry.path().is_dir()) {
                        next.push(entry.path());
                    }
                }
            } else {
                let candidate = base.join(segment);
                if last || candidate.is_dir() {
                    next.push(candidate);
                }
            }
        }
        bases = next;
        if bases.is_empty() {
            bail!(
                "glob `{pattern}` matched no files under {}",
                build_dir.display()
            );
        }
    }
    for base in bases {
        if !base.is_file() {
            continue;
        }
        let rel = base
            .strip_prefix(build_dir)
            .unwrap_or(&base)
            .to_string_lossy()
            .replace('\\', "/");
        let relative = if let Some(target) = target_override {
            let target = normalize_rel(target, "resource target")?;
            if target.ends_with('/') {
                format!(
                    "{}{}",
                    target,
                    base.file_name().unwrap_or_default().to_string_lossy()
                )
            } else {
                target
            }
        } else {
            normalize_rel(&rel, "resource")?
        };
        files.push(SnapshotFile {
            relative,
            source: base,
            origin: "resources (glob)",
        });
    }
    Ok(())
}

fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    fn go(p: &[char], n: &[char]) -> bool {
        if p.is_empty() {
            return n.is_empty();
        }
        match p[0] {
            '*' => go(&p[1..], n) || (!n.is_empty() && go(p, &n[1..])),
            '?' => !n.is_empty() && go(&p[1..], &n[1..]),
            c => !n.is_empty() && c == n[0] && go(&p[1..], &n[1..]),
        }
    }
    go(&p, &n)
}

/// External binaries in Tauri are built with a target-triple suffix
/// (`sidecar-x86_64-pc-windows-msvc.exe`) but installed under their plain
/// name (`sidecar.exe`). Find the suffixed build artifact deterministically.
fn collect_external_bins(
    config: &serde_json::Value,
    build_dir: &Path,
    files: &mut Vec<SnapshotFile>,
) -> anyhow::Result<()> {
    let Some(bins) = config.get("bundle").and_then(|b| b.get("externalBin")) else {
        return Ok(());
    };
    let serde_json::Value::Array(entries) = bins else {
        bail!("bundle.externalBin must be an array");
    };
    for entry in entries {
        let declared = entry
            .as_str()
            .context("externalBin entry is not a string")?;
        let declared = declared.trim_start_matches("./").replace('\\', "/");
        let file_name = declared.rsplit('/').next().unwrap_or(&declared);
        let parent = declared.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        let search_dir = build_dir.join(parent);
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&search_dir) {
            for item in rd.filter_map(Result::ok) {
                let name = item.file_name().to_string_lossy().to_string();
                let is_exe = name.to_ascii_lowercase().ends_with(".exe");
                if is_exe
                    && (name == format!("{file_name}.exe")
                        || name.starts_with(&format!("{file_name}-")))
                {
                    candidates.push(item.path());
                }
            }
        }
        candidates.sort();
        let source = match candidates.len() {
            0 => bail!(
                "externalBin `{declared}` not found under {} (expected `{file_name}-<target-triple>.exe`)",
                search_dir.display()
            ),
            1 => candidates.remove(0),
            n if n > 1 => bail!(
                "externalBin `{declared}` matched {n} files under {}; rename or remove stale triples",
                search_dir.display()
            ),
            _ => unreachable!(),
        };
        let relative = normalize_rel(
            format!("{parent}/{file_name}.exe").trim_start_matches('/'),
            "externalBin",
        )?;
        files.push(SnapshotFile {
            relative,
            source,
            origin: "externalBin",
        });
    }
    Ok(())
}

fn dedupe(files: Vec<SnapshotFile>) -> anyhow::Result<Vec<SnapshotFile>> {
    let mut seen = BTreeMap::new();
    for file in files {
        let key = file.relative.to_ascii_lowercase();
        if let Some(previous) = seen.get(&key) {
            let previous: &SnapshotFile = previous;
            if previous.source != file.source {
                bail!(
                    "two declarations map to the same installed path `{}` ({} vs {})",
                    file.relative,
                    previous.source.display(),
                    file.source.display()
                );
            }
        } else {
            seen.insert(key, file);
        }
    }
    Ok(seen.into_values().collect())
}

pub fn run(args: &TauriSnapshotArgs) -> anyhow::Result<()> {
    let config_path = find_config(&args.dir)?;
    let config_root = config_path.parent().context("config has no parent")?;
    let raw =
        std::fs::read(&config_path).with_context(|| format!("read {}", config_path.display()))?;
    let config: serde_json::Value =
        serde_json::from_slice(&raw).with_context(|| format!("parse {}", config_path.display()))?;

    let build_dir = args
        .from
        .clone()
        .unwrap_or_else(|| args.dir.join("target/release"));
    if !build_dir.is_dir() {
        bail!(
            "build output directory not found: {} (run `tauri build` first or pass --from)",
            build_dir.display()
        );
    }
    let out_dir = args
        .out
        .clone()
        .unwrap_or_else(|| args.dir.join("release/snapshot"));

    let binary = main_binary_name(&config, args.main_binary.as_deref())?;
    let main_source = build_dir.join(format!("{binary}.exe"));
    if !main_source.is_file() {
        bail!(
            "main binary not found: {} (check bundle.mainBinaryName / --main-binary)",
            main_source.display()
        );
    }

    let mut files = vec![SnapshotFile {
        relative: format!("{binary}.exe"),
        source: main_source,
        origin: "mainBinaryName",
    }];
    // Resources are declared relative to the Tauri config directory, not the
    // build output; Tauri copies them verbatim into the installed tree.
    collect_resources(&config, config_root, &mut files)?;
    collect_external_bins(&config, &build_dir, &mut files)?;
    let files = dedupe(files)?;

    if out_dir.exists() {
        if !args.clean {
            bail!(
                "snapshot directory already exists: {} (pass --clean to replace)",
                out_dir.display()
            );
        }
        std::fs::remove_dir_all(&out_dir)
            .with_context(|| format!("clean {}", out_dir.display()))?;
    }
    std::fs::create_dir_all(&out_dir).with_context(|| format!("create {}", out_dir.display()))?;

    let mut copied = Vec::new();
    for file in &files {
        let relative = delta_update_engine::path::validate_install_path(&file.relative)
            .with_context(|| format!("snapshot path {}", file.relative))?;
        let dest = out_dir.join(relative.to_path_buf());
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        std::fs::copy(&file.source, &dest)
            .with_context(|| format!("copy {} -> {}", file.source.display(), dest.display()))?;
        copied.push((file.relative.clone(), file.source.clone(), file.origin));
    }

    if args.json {
        let entries: Vec<serde_json::Value> = copied
            .iter()
            .map(|(rel, src, origin)| {
                serde_json::json!({
                    "path": rel, "source": src, "origin": origin,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "v": 1,
                "tool": "delta-update-cli",
                "config": config_path,
                "build_dir": build_dir,
                "snapshot": out_dir,
                "files": entries,
                "note": "point `release --to` at the snapshot directory, NOT target/release",
            }))?
        );
    } else {
        output::info(&format!("snapshot: {}", out_dir.display()));
        output::info(&format!("source config: {}", config_path.display()));
        output::info(&format!(
            "{} files (must match the installed tree):",
            copied.len()
        ));
        for (rel, src, origin) in &copied {
            output::info(&format!("  {rel}  <- {}  [{origin}]", src.display()));
        }
        output::info(
            "next: delta-update release --to <snapshot> --from <old snapshot> --version <v> ...",
        );
        output::warn("uninstall.exe is created by NSIS and is NOT part of the manifest; the updater will leave it untouched by design");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src-tauri/resources")).unwrap();
        std::fs::create_dir_all(dir.path().join("target/release/binaries")).unwrap();
        std::fs::write(
            dir.path().join("src-tauri/tauri.conf.json"),
            r#"{
            "productName": "Soul Realm",
            "bundle": {
                "mainBinaryName": "soul-realm-client",
                "resources": ["resources/*.png"],
                "externalBin": ["binaries/sidecar"]
            }
        }"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("target/release/soul-realm-client.exe"),
            b"exe",
        )
        .unwrap();
        std::fs::write(dir.path().join("src-tauri/resources/icon.png"), b"png").unwrap();
        std::fs::write(
            dir.path()
                .join("target/release/binaries/sidecar-x86_64-pc-windows-msvc.exe"),
            b"sidecar",
        )
        .unwrap();
        dir
    }

    #[test]
    fn snapshot_matches_install_layout() {
        let dir = fixture();
        let args = TauriSnapshotArgs {
            dir: dir.path().to_path_buf(),
            from: None,
            out: None,
            main_binary: None,
            clean: false,
            json: true,
        };
        run(&args).unwrap();
        let snap = dir.path().join("release/snapshot");
        assert_eq!(
            std::fs::read(snap.join("soul-realm-client.exe")).unwrap(),
            b"exe"
        );
        assert_eq!(
            std::fs::read(snap.join("resources/icon.png")).unwrap(),
            b"png"
        );
        assert_eq!(
            std::fs::read(snap.join("binaries/sidecar.exe")).unwrap(),
            b"sidecar"
        );
        assert!(!snap.join("uninstall.exe").exists());
    }

    #[test]
    fn refuses_to_overwrite_without_clean() {
        let dir = fixture();
        let args = TauriSnapshotArgs {
            dir: dir.path().to_path_buf(),
            from: None,
            out: None,
            main_binary: None,
            clean: false,
            json: true,
        };
        run(&args).unwrap();
        assert!(run(&args).is_err());
    }

    #[test]
    fn directory_resources_are_flattened() {
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("assets/nested");
        std::fs::create_dir_all(&assets).unwrap();
        std::fs::write(assets.join("logo.png"), b"logo").unwrap();
        let mut files = Vec::new();
        collect_dir_files(&dir.path().join("assets"), "resources/assets", &mut files).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].relative, "resources/assets/nested/logo.png");
    }

    #[test]
    fn glob_and_relative_helpers() {
        assert!(glob_match("*.png", "icon.png"));
        assert!(!glob_match("*.png", "icon.jpg"));
        assert!(glob_match("app-?.exe", "app-1.exe"));
        assert_eq!(
            normalize_rel("resources/icon.png", "resource").unwrap(),
            "resources/icon.png"
        );
        assert!(normalize_rel("../escape", "resource").is_err());
    }
}
