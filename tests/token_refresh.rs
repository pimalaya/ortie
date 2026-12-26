//! # Token refresh
//!
//! `token refresh` and the refresh `token show` makes on its own, against
//! a mock token endpoint refusing the refresh token as `invalid_grant`,
//! as a server rotating refresh tokens does once another process of the
//! same account refreshed first (waiting on the owner's question Q3 of
//! the two-level-tests change), and against no endpoint at all.

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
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

/// The failure object a `--json` run printed, failing unless it exited
/// with 1.
fn json_failure(out: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    from_slice(&out.stdout).unwrap()
}

/// The token JSON the storage file holds.
fn stored(token: &Path) -> Value {
    from_str(&fs::read_to_string(token).unwrap()).unwrap()
}

/// The token the account read before refreshing, expired.
const STALE: &str = r#"{"access_token":"at-stale","token_type":"Bearer","expires_in":3600,"issued_at":1000,"refresh_token":"rt-stale"}"#;

/// Starts a token endpoint refusing every request as `invalid_grant`,
/// first writing `rotated` to `token` when given, as a concurrent
/// refresh of the same account would have.
fn start_mock(token: PathBuf, rotated: Option<&'static str>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);

            if let Some(rotated) = rotated {
                fs::write(&token, rotated).unwrap();
            }

            let body = r#"{"error":"invalid_grant"}"#;
            let resp = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });

    addr
}

/// An account refreshing at `endpoint`, its store seeded with [`STALE`].
fn write_account(dir: &Path, endpoint: &str) -> (PathBuf, PathBuf) {
    let lines = format!("client-id = \"c\"\nendpoints.token = \"{endpoint}\"");
    write_config(dir, "a", &lines, STALE)
}

#[test]
fn a_refresh_another_process_won_takes_the_token_it_stored() {
    let dir = TempDir::new().unwrap();
    let (config, token) = write_account(dir.path(), "http://127.0.0.1:1/token");
    let rotated = r#"{"access_token":"at-rotated","token_type":"Bearer","expires_in":3600,"refresh_token":"rt-rotated"}"#;
    let addr = start_mock(token.clone(), Some(rotated));

    let config_text = fs::read_to_string(&config).unwrap();
    let config_text =
        config_text.replace("http://127.0.0.1:1/token", &format!("http://{addr}/token"));
    fs::write(&config, config_text).unwrap();

    let show = ortie(&config, &["token", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert_eq!(show.status.code(), Some(0), "{stdout}");
    assert_eq!(stdout, "at-rotated\n");

    fs::write(&token, STALE).unwrap();
    let refresh = ortie(&config, &["--json", "token", "refresh"]);
    let stdout = String::from_utf8_lossy(&refresh.stdout);
    assert_eq!(refresh.status.code(), Some(0), "{stdout}");
    assert!(stdout.starts_with(r#"{"account":"a","#), "{stdout}");
    assert_eq!(stored(&token)["access_token"], "at-rotated");
}

/// A refresh `token show` makes on its own says so when the endpoint
/// cannot be reached, rather than a bare connection error.
#[test]
fn an_unreachable_refresh_is_named_a_refresh() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_account(dir.path(), "http://127.0.0.1:1/token");

    let failure = json_failure(&ortie(&config, &["--json", "token", "show"]));
    assert_eq!(failure["error"], "Refresh access token error", "{failure}");
}
