//! # Google live suite
//!
//! The binary against Google, on the Google account of README.md with a
//! made-up client. Ortie has no headless grant Google accepts, so
//! the suite is `anonymous` only and touches no account.
//!
//! Run with `cargo test --test google -- --ignored`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, from_slice};

/// Writes a configuration holding `name` as the default account, made
/// of `lines` and storing its token in token.json beside it through
/// `cat` and `tee`, the file seeded with `token`. Returns the
/// configuration and token paths.
fn write_config(dir: &Path, name: &str, lines: &str, token: &str) -> (PathBuf, PathBuf) {
    let token_path = dir.join("token.json");
    fs::write(&token_path, token).unwrap();

    let config = dir.join("config.toml");
    let t = token_path.display();
    let storage = format!(
        "storage.read.command = [\"cat\", \"{t}\"]\nstorage.write.command = [\"tee\", \"{t}\"]"
    );
    let account = format!("[accounts.{name}]\ndefault = true\n{lines}\n{storage}\n");
    fs::write(&config, account).unwrap();

    (config, token_path)
}

/// Runs the built binary against `config`, its stdin closed.
fn ortie(config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ortie"))
        .arg("-c")
        .arg(config)
        .args(args)
        .output()
        .unwrap()
}

/// The failure object a `--json` run printed, failing unless it exited
/// with 1.
fn json_failure(out: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    from_slice(&out.stdout).unwrap()
}

/// The fields of the README's `[accounts.<name>]` block, its header and
/// storage commands left to [`write_config`], each line setting a key of
/// `overrides` set to its value instead.
fn readme_account(name: &str, overrides: &[(&str, &str)]) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let readme = fs::read_to_string(path).unwrap();
    let header = format!("[accounts.{name}]");

    let mut lines = readme.lines().skip_while(|line| *line != header).skip(1);
    let mut account = String::new();

    for line in lines
        .by_ref()
        .take_while(|line| *line != "```" && !line.starts_with('['))
    {
        if line.is_empty() || line.starts_with("storage.") {
            continue;
        }

        let key = line.split(" = ").next().unwrap_or_default();

        match overrides.iter().find(|(k, _)| *k == key) {
            Some((key, value)) => account.push_str(&format!("{key} = {value}\n")),
            None => account.push_str(&format!("{line}\n")),
        }
    }

    assert!(!account.is_empty(), "no {header} block in README.md");
    account
}

mod anonymous {
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    use serde_json::{Value, from_str};
    use tempfile::TempDir;

    use crate::{json_failure, ortie, readme_account, write_config};

    /// A token the server never issued.
    const MADE_UP: &str = r#"{"access_token":"made-up","token_type":"Bearer","refresh_token":"made-up","issued_at":1000}"#;

    /// Writes the README's Google account on a made-up client, its
    /// storage seeded with `token`.
    fn write_account(dir: &Path, token: &str) -> (PathBuf, PathBuf) {
        let client = [
            (
                "client-id",
                "\"000000000000-made-up.apps.googleusercontent.com\"",
            ),
            ("client-secret.raw", "\"made-up\""),
        ];
        write_config(dir, "google", &readme_account("google", &client), token)
    }

    #[test]
    #[ignore = "requires network and --ignored"]
    fn auth_resume_rejected() {
        let dir = TempDir::new().unwrap();
        let (config, token) = write_account(dir.path(), "");

        let args = [
            "--json",
            "auth",
            "resume",
            "--state=state",
            "--pkce=verifier-verifier-verifier-verifier-verifier",
            "--redirect-uri=http://127.0.0.1:1/",
            "http://127.0.0.1:1/?code=made-up&state=state",
        ];
        let error = json_failure(&ortie(&config, &args));

        let message = error["error"].as_str().unwrap_or_default();
        assert!(message.contains("(code invalid_client)"), "{error}");
        assert_eq!(error["code"], "client-invalid", "{error}");
        assert_eq!(fs::read_to_string(token).unwrap(), "");
    }

    #[test]
    #[ignore = "requires network and --ignored"]
    fn token_revoke_rejected() {
        let dir = TempDir::new().unwrap();
        let (config, token) = write_account(dir.path(), MADE_UP);

        let error = json_failure(&ortie(&config, &["--json", "token", "revoke"]));

        // Google answers `invalid_token`, a code outside RFC 7009's.
        let message = error["error"].as_str().unwrap_or_default();
        assert!(message.contains("Revoke token error"), "{error}");
        assert_eq!(fs::read_to_string(token).unwrap(), MADE_UP);
    }

    /// `account check` on the README account reaches every endpoint its
    /// grant uses: each answers a `HEAD` carrying no credential with an
    /// HTTP status, the made-up token stored never being sent.
    #[test]
    #[ignore = "requires network and --ignored"]
    fn account_check_reaches_every_endpoint() {
        let dir = TempDir::new().unwrap();
        let (config, _) = write_account(dir.path(), MADE_UP);

        let out = ortie(&config, &["--json", "account", "check"]);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(0), "{stdout}");

        let result: Value = from_str(stdout.lines().last().unwrap()).unwrap();
        let checks = result["checks"].as_array().unwrap();
        assert!(
            checks
                .iter()
                .any(|check| check["check"] == "endpoints.token"),
            "{result}"
        );
        for check in checks {
            assert_eq!(check["ok"], true, "{result}");
        }
    }
}
