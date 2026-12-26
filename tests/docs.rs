//! # README terminal block
//!
//! The command line the README shows under its description, run against
//! a stored token, prints the JSON the README shows after it (readme-006).

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, from_slice, from_str};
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

/// The token the README's block inspects, issued at 2026-11-21T08:00:00Z
/// for an hour.
const TOKEN: &str = r#"{"access_token":"made-up","token_type":"Bearer","expires_in":3600,"issued_at":1795248000,"refresh_token":"made-up","scope":"https://mail.google.com/ https://www.googleapis.com/auth/calendar"}"#;

/// The content of the first fenced block of `lang` in `text`, and the
/// rest of `text` after it.
fn fenced<'a>(text: &'a str, lang: &str) -> (&'a str, &'a str) {
    let open = format!("```{lang}\n");
    let start = text.find(&open).expect("a fenced block") + open.len();
    let end = start + text[start..].find("\n```").expect("a closing fence");
    (&text[start..end], &text[end + 4..])
}

#[test]
fn the_readme_header_block_prints_what_it_shows() {
    let readme = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let (command, rest) = fenced(&readme, "sh");
    let (shown, _) = fenced(rest, "json");
    let args: Vec<&str> = command
        .strip_prefix("$ ortie ")
        .expect("an ortie command line")
        .split_whitespace()
        .collect();

    let dir = TempDir::new().unwrap();
    let (config, _) = write_config(dir.path(), "example", "client-id = \"c\"", TOKEN);
    let out = ortie(&config, &args);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");

    let printed: Value = from_slice(&out.stdout).unwrap();
    let shown: Value = from_str(shown).unwrap();
    assert_eq!(printed, shown);
}
