//! # Device grant
//!
//! The device authorization grant run in one REPL session, driving the
//! real binary against a local mock authorization server, which waits on
//! the owner's question Q3 of the two-level-tests change.

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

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

/// Runs the built binary against `config`, `input` written to its stdin.
fn ortie_with_input(config: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ortie"))
        .arg("-c")
        .arg(config)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

/// Starts a mock authorization server issuing a device code.
///
/// It answers the first token poll with `authorization_pending` and the
/// next with a token, counting the polls it received.
fn start_mock() -> (SocketAddr, Arc<AtomicUsize>, thread::JoinHandle<()>) {
    start_mock_with(r#""expires_in":60,"interval":1"#, None)
}

/// The mock of [`start_mock`], its device code answer carrying `timing`
/// as its lifetime and interval members, and every token poll answered
/// with the error body `refusal` when given.
fn start_mock_with(
    timing: &'static str,
    refusal: Option<&'static str>,
) -> (SocketAddr, Arc<AtomicUsize>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let polls = Arc::new(AtomicUsize::new(0));
    let polls_t = Arc::clone(&polls);
    let handle = thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 8192];
            let Ok(n) = stream.read(&mut buf) else {
                continue;
            };
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .unwrap_or("/");
            let (status, body): (u16, String) = if path.starts_with("/devicecode") {
                (
                    200,
                    format!(
                        r#"{{"device_code":"dc-test","user_code":"USER","verification_uri":"http://{addr}/d",{timing}}}"#
                    ),
                )
            } else if path.starts_with("/token") {
                let first = polls_t.fetch_add(1, Ordering::SeqCst) == 0;
                if let Some(refusal) = refusal {
                    (400, refusal.into())
                } else if first {
                    (400, r#"{"error":"authorization_pending"}"#.into())
                } else {
                    (
                        200,
                        r#"{"access_token":"at-test","token_type":"Bearer","expires_in":3600}"#
                            .into(),
                    )
                }
            } else {
                (404, r#"{"error":"not_found"}"#.into())
            };
            let resp = format!(
                "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    thread::sleep(Duration::from_millis(20));
    (addr, polls, handle)
}

/// Writes a device account reaching the mock at `addr`, with
/// file-backed storage, returning the config and token paths.
fn write_device_config(dir: &Path, addr: SocketAddr) -> (PathBuf, PathBuf) {
    let lines = format!(
        "client-id = \"c\"\ngrant = \"device\"\nendpoints.device-authorization = \"http://{addr}/devicecode\"\nendpoints.token = \"http://{addr}/token\""
    );

    write_config(dir, "device", &lines, "")
}

/// The whole grant runs in one REPL session.
///
/// A non-interactive auth get prints the device response and hands off,
/// auth resume polls and stores, and token show serves the freshly
/// issued token from the in-memory account.
#[test]
fn repl_auth_get_resume_then_token_show() {
    let (addr, polls, _h) = start_mock();
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path(), addr);

    let input = b"auth get\nauth resume dc-test\ntoken show\nquit\n";
    let out = ortie_with_input(&config, &["repl"], input);

    assert!(out.status.success(), "{out:?}");
    assert!(polls.load(Ordering::SeqCst) >= 2);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("at-test"),
        "token show should print the issued token; stdout: {stdout}"
    );
}
