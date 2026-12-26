//! # Failure codes
//!
//! The codes of the failures Ortie meets before any server answers: an
//! account it cannot resolve, a token the account does not store, an
//! endpoint it does not configure, and an authorization redirect carrying
//! another state than the request.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, from_slice};
use tempfile::TempDir;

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

/// Writes an authorization code account whose endpoints point at a
/// closed port, storing `token`.
fn write_account(dir: &Path, extra: &str, token: &str) -> (PathBuf, PathBuf) {
    let lines = format!("client-id = \"c\"\n{extra}");
    write_config(dir, "codes", &lines, token)
}

/// Runs `args` under `--json` against an account of `extra` lines
/// storing `token`, answering the failure object.
fn failure_of(extra: &str, token: &str, args: &[&str]) -> Value {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_account(dir.path(), extra, token);
    let args: Vec<_> = ["--json"].iter().chain(args).copied().collect();

    json_failure(&ortie(&config, &args))
}

const TOKEN: &str = r#"{"access_token":"at","token_type":"Bearer"}"#;

#[test]
fn a_token_the_account_does_not_store_is_coded_token_missing() {
    let failure = failure_of("", "", &["token", "show"]);
    assert_eq!(failure["code"], "token-missing", "{failure}");

    let extra = "endpoints.token = \"http://127.0.0.1:1/token\"";
    let failure = failure_of(extra, TOKEN, &["token", "refresh"]);
    assert_eq!(failure["code"], "token-missing", "{failure}");
    assert_eq!(failure["error"], "Missing refresh token", "{failure}");
}

#[test]
fn an_endpoint_the_account_does_not_configure_is_coded_endpoint_missing() {
    let failure = failure_of("", TOKEN, &["token", "revoke"]);
    assert_eq!(failure["code"], "endpoint-missing", "{failure}");

    let message = "Missing endpoints.revocation in the account config";
    assert_eq!(failure["error"], message, "{failure}");
}

#[test]
fn a_redirect_of_another_state_is_coded_state_mismatch() {
    let extra = "endpoints.token = \"http://127.0.0.1:1/token\"";

    for uri in [
        "http://127.0.0.1:1/?code=c&state=other",
        "http://127.0.0.1:1/?code=c",
    ] {
        let args = ["auth", "resume", "--state=state", uri];
        let failure = failure_of(extra, "", &args);
        assert_eq!(failure["code"], "state-mismatch", "{uri}: {failure}");
    }
}

/// Runs `token show` under `--json` against `config` with the `-a`
/// arguments `account`, answering the failure object.
fn account_failure(config: &str, account: &[&str]) -> Value {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, config).unwrap();

    let args: Vec<_> = ["--json"]
        .iter()
        .chain(account)
        .chain(&["token", "show"])
        .copied()
        .collect();

    json_failure(&ortie(&path, &args))
}

/// An account of `name`, marked default when `default` is set, storing
/// no token.
fn account(name: &str, default: bool) -> String {
    account_reading(name, default, "\"true\"")
}

/// An account of `name`, marked default when `default` is set, reading
/// its token with the TOML command `read`.
fn account_reading(name: &str, default: bool, read: &str) -> String {
    format!(
        "[accounts.{name}]\ndefault = {default}\nclient-id = \"c\"\n\
         storage.read.command = {read}\nstorage.write.command = \"true\"\n"
    )
}

#[test]
fn an_account_resolution_failure_carries_its_code() {
    let config = account("a", true) + &account("b", false);
    let failure = account_failure(&config, &["-a", "nope"]);
    assert_eq!(failure["code"], "account-missing", "{failure}");

    let config = account("a", false) + &account("b", false);
    let failure = account_failure(&config, &[]);
    assert_eq!(failure["code"], "account-default-missing", "{failure}");

    let config = account("a", true) + &account("b", true);
    let failure = account_failure(&config, &[]);
    assert_eq!(failure["code"], "account-default-several", "{failure}");
}

/// `default` names the account called so, never the one marked default.
#[test]
fn default_is_an_account_name_like_any_other() {
    let config = account("a", true);
    let failure = account_failure(&config, &["-a", "default"]);
    assert_eq!(failure["code"], "account-missing", "{failure}");

    let message = "Account `default` not found, the configuration holds: a, omit `-a` \
                   to take the account marked default";
    assert_eq!(failure["error"], message, "{failure}");

    // NOTE: `a` stores a token, so only taking `default` fails.
    let read = format!("[\"echo\", '{TOKEN}']");
    let config = account("default", false) + &account_reading("a", true, &read);
    let failure = account_failure(&config, &["-a", "default"]);
    assert_eq!(failure["code"], "token-missing", "{failure}");
}
