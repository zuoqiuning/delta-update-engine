//! `config`: in-place edits of `plugins.delta-update` that stay atomic and
//! keep a `.bak`. Endpoint changes otherwise mean hand-editing JSON and
//! forgetting that an endpoint change requires rebuilding the binary.

use anyhow::{bail, Context};
use url::Url;

use crate::cli::{ConfigArgs, ConfigCommand};
use crate::output;

pub fn run(args: &ConfigArgs) -> anyhow::Result<()> {
    match &args.command {
        ConfigCommand::SetEndpoint(set) => set_endpoint(set),
    }
}

fn set_endpoint(args: &crate::cli::ConfigSetEndpointArgs) -> anyhow::Result<()> {
    let parsed = Url::parse(&args.endpoint).context("endpoint is not a valid URL")?;
    if parsed.scheme() != "https" {
        bail!("endpoint must use HTTPS (plain HTTP is only for local development)");
    }
    if !args.allow_placeholder && crate::scaffold::is_placeholder_endpoint(&args.endpoint) {
        bail!(
            "endpoint `{}` is a placeholder; the packaged app would never receive updates. Pass --allow-placeholder only for local scaffolding tests",
            args.endpoint
        );
    }

    let path = crate::scaffold::find_tauri_config(&args.dir)?;
    let raw = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
    let mut value: serde_json::Value =
        serde_json::from_slice(&raw).with_context(|| format!("parse {}", path.display()))?;

    let endpoint_slot = value
        .get_mut("plugins")
        .and_then(|plugins| plugins.get_mut("delta-update"))
        .and_then(|section| section.get_mut("endpoint"))
        .with_context(|| {
            format!(
                "{} has no plugins.delta-update.endpoint; run `delta-update init` first",
                path.display()
            )
        })?;
    *endpoint_slot = serde_json::Value::String(args.endpoint.clone());

    let backup = path.with_extension("json.bak");
    if !backup.exists() {
        std::fs::write(&backup, &raw).with_context(|| format!("write {}", backup.display()))?;
    }
    let mut bytes = serde_json::to_vec_pretty(&value).context("serialize tauri.conf.json")?;
    bytes.push(b'\n');
    crate::scaffold::write_atomic(&path, &bytes)
        .with_context(|| format!("write {}", path.display()))?;

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "v": 1,
                "tool": "delta-update-cli",
                "config": path,
                "endpoint": args.endpoint,
                "rebuild_required": true,
            }))?
        );
    } else {
        output::info(&format!(
            "endpoint set to {} in {}",
            args.endpoint,
            path.display()
        ));
        output::warn("endpoint is compiled into the binary: rebuild and republish the app for this change to take effect");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src-tauri")).unwrap();
        std::fs::write(
            dir.path().join("src-tauri/tauri.conf.json"),
            r#"{"plugins":{"delta-update":{"endpoint":"https://your-bucket.cos.ap-guangzhou.myqcloud.com/manifests/latest.json","signing_public_keys":[]}}}"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn sets_endpoint_and_keeps_a_backup() {
        let dir = project();
        let args = crate::cli::ConfigSetEndpointArgs {
            endpoint: "https://real-bucket.cos.ap-shanghai.myqcloud.com/manifests/latest.json"
                .into(),
            dir: dir.path().to_path_buf(),
            allow_placeholder: false,
            json: false,
        };
        run(&crate::cli::ConfigArgs {
            command: ConfigCommand::SetEndpoint(args),
        })
        .unwrap();
        let config = dir.path().join("src-tauri/tauri.conf.json");
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&config).unwrap()).unwrap();
        assert_eq!(
            value["plugins"]["delta-update"]["endpoint"]
                .as_str()
                .unwrap(),
            "https://real-bucket.cos.ap-shanghai.myqcloud.com/manifests/latest.json"
        );
        assert!(config.with_extension("json.bak").exists());
    }

    #[test]
    fn placeholder_and_http_are_rejected() {
        assert!(Url::parse("http://localhost:8123/manifests/latest.json").is_ok());
        let dir = project();
        let args = crate::cli::ConfigSetEndpointArgs {
            endpoint: crate::scaffold::PLACEHOLDER_ENDPOINT.into(),
            dir: dir.path().to_path_buf(),
            allow_placeholder: false,
            json: false,
        };
        assert!(run(&crate::cli::ConfigArgs {
            command: ConfigCommand::SetEndpoint(args)
        })
        .is_err());
    }
}
