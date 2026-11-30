//! `keygen`: create a minisign key pair that the engine can actually read.
//!
//! The engine's `load_secret_key` deliberately refuses unencrypted keys:
//! `minisign -W` stores an all-zero checksum that this crate cannot validate.
//! Requiring a non-empty password here removes the most common first-run
//! failure ("Wrong password for that key" after following the README).

use std::io::Cursor;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};

use crate::cli::KeygenArgs;
use crate::output;

/// A freshly generated pair, kept in memory so tests never touch a real key.
struct GeneratedKey {
    secret_box: Vec<u8>,
    public_box: Vec<u8>,
    public_key_b64: String,
    key_id: String,
}

fn generate(name: &str, password: &str) -> anyhow::Result<GeneratedKey> {
    if password.is_empty() {
        bail!("a non-empty password is required; unencrypted keys cannot be read by the engine");
    }
    // `generate_encrypted_keypair(Some(""))` produces an *unencrypted* key, so
    // a non-empty password is not just policy -- it is what makes the box
    // loadable by `pipeline::sign::load_secret_key`.
    let keypair = minisign::KeyPair::generate_encrypted_keypair(Some(password.to_string()))
        .context("generate minisign key pair")?;
    let public_key = &keypair.pk;
    let public_key_b64 = public_key.to_base64();
    let key_id = public_key
        .keynum()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<String>();

    // Self-check before writing anything: the freshly created box must be
    // loadable with the same password and its signature must verify.
    let secret_box = keypair
        .sk
        .to_box(Some(name))
        .context("encode secret key")?
        .to_bytes();
    let public_box = public_key.to_box().context("encode public key")?.to_bytes();

    let secret_text = String::from_utf8(secret_box.clone()).context("secret key is not UTF-8")?;
    let secret = minisign::SecretKey::from_box(secret_text.into(), Some(password.to_string()))
        .context("the generated secret key could not be reloaded")?;
    let probe = b"delta-update keygen self-check";
    let signature = minisign::sign(
        None,
        &secret,
        Cursor::new(probe),
        None,
        Some("delta-update manifest"),
    )
    .context("self-check signature")?
    .to_bytes();
    delta_update_engine::crypto::verify_manifest(
        probe,
        std::str::from_utf8(&signature).context("signature is not UTF-8")?,
        std::slice::from_ref(&public_key_b64),
    )
    .context("self-check verification")?;

    Ok(GeneratedKey {
        secret_box,
        public_box,
        public_key_b64,
        key_id,
    })
}

fn safe_stem(name: &str) -> anyhow::Result<&str> {
    let stem = name.trim();
    if stem.is_empty()
        || stem.len() > 64
        || stem.chars().any(|c| {
            c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        || std::path::Path::new(stem)
            .file_name()
            .and_then(|s| s.to_str())
            != Some(stem)
    {
        bail!("invalid --name: use a plain file name without path separators (max 64 chars)");
    }
    Ok(stem)
}

fn write_atomic_new(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if path.exists() {
        bail!("refusing to overwrite existing {}", path.display());
    }
    let parent = path.parent().context("key path has no parent directory")?;
    std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("create a temporary file in {}", parent.display()))?;
    std::io::Write::write_all(&mut temp, bytes).context("write key bytes")?;
    temp.as_file().sync_all().context("flush key file")?;
    // persist_noclobber keeps the no-overwrite guarantee across the check/write
    // race: a concurrently created key is never silently replaced.
    temp.persist_noclobber(path)
        .map_err(|error| anyhow::anyhow!("write {}: {}", path.display(), error.error))?;
    Ok(())
}

fn write_pair(
    out_dir: &Path,
    name: &str,
    key: &GeneratedKey,
) -> anyhow::Result<(PathBuf, PathBuf)> {
    let stem = safe_stem(name)?;
    std::fs::create_dir_all(out_dir).with_context(|| format!("create {}", out_dir.display()))?;
    let secret_path = out_dir.join(format!("{stem}.key"));
    let public_path = out_dir.join(format!("{stem}.pub"));
    write_atomic_new(&secret_path, &key.secret_box)?;
    write_atomic_new(&public_path, &key.public_box)?;
    Ok((secret_path, public_path))
}

pub fn run(args: &KeygenArgs) -> anyhow::Result<()> {
    let password = std::env::var(&args.password_env).unwrap_or_default();
    if password.is_empty() {
        bail!(
            "environment variable {} is empty; set it to a non-empty password first (the key must be password-protected for the engine to read it)",
            args.password_env
        );
    }
    let key = generate(&args.name, &password)?;
    let (secret_path, public_path) = write_pair(&args.out, &args.name, &key)?;

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "v": 1,
                "tool": "delta-update-cli",
                "secret_key": secret_path,
                "public_key_file": public_path,
                "public_key": key.public_key_b64,
                "key_id": key.key_id,
                "password_env": args.password_env,
            }))?
        );
    } else {
        output::info(&format!("secret key: {}", secret_path.display()));
        output::info(&format!("public key file: {}", public_path.display()));
        output::info("add to tauri.conf.json plugins.delta-update.signing_public_keys:");
        output::info(&key.public_key_b64);
        output::info(&format!("key id: {}", key.key_id));
        output::info(&format!(
            "keep {} secret; set {} when running `delta-update release`",
            secret_path.display(),
            args.password_env
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_key_is_loadable_and_verifies() {
        // generate() self-verifies; here we lock the file round-trip too.
        let key = generate("release-1", "correct horse battery staple").unwrap();
        assert_eq!(key.key_id.len(), 16);
        assert!(key
            .key_id
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
        let dir = tempfile::tempdir().unwrap();
        let (secret, public) = write_pair(dir.path(), "release-1", &key).unwrap();
        assert_eq!(std::fs::read(&secret).unwrap(), key.secret_box);
        assert_eq!(std::fs::read(&public).unwrap(), key.public_box);
        let loaded = minisign::SecretKey::from_box(
            std::fs::read_to_string(&secret).unwrap().into(),
            Some("correct horse battery staple".to_string()),
        )
        .unwrap();
        assert_eq!(
            minisign::PublicKey::from_secret_key(&loaded)
                .unwrap()
                .to_base64(),
            key.public_key_b64
        );
    }

    #[test]
    fn empty_password_is_rejected() {
        assert!(generate("release-1", "").is_err());
    }

    #[test]
    fn refuses_path_like_names() {
        let dir = tempfile::tempdir().unwrap();
        let key = generate("x", "password").unwrap();
        assert!(write_pair(dir.path(), "../escape", &key).is_err());
        assert!(write_pair(dir.path(), "", &key).is_err());
    }
}
