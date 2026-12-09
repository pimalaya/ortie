//! # Token refresh
//!
//! `token refresh` and the refresh `token show` makes on its own, against
//! a mock token endpoint refusing the refresh token as `invalid_grant`,
//! as a server rotating refresh tokens does once another process of the
//! same account refreshed first, against no endpoint at all, and against
//! an `https` one reading the ALPN extension the connection sends.

mod common;

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use tempfile::TempDir;

use crate::common::*;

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

#[test]
fn a_refused_refresh_with_an_unchanged_store_stays_refused() {
    let dir = TempDir::new().unwrap();
    let (config, token) = write_account(dir.path(), "http://127.0.0.1:1/token");
    let addr = start_mock(token.clone(), None);

    let config_text = fs::read_to_string(&config).unwrap();
    let config_text =
        config_text.replace("http://127.0.0.1:1/token", &format!("http://{addr}/token"));
    fs::write(&config, config_text).unwrap();

    let failure = json_failure(&ortie(&config, &["--json", "token", "show"]));
    assert_eq!(failure["code"], "grant-invalid", "{failure}");
    assert_eq!(stored(&token)["access_token"], "at-stale");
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

/// Starts an `https` token endpoint that reads the TLS ClientHello of the
/// first connection, hands it over, then closes.
fn start_client_hello_catcher() -> (SocketAddr, mpsc::Receiver<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();

        let mut head = [0u8; 5];
        stream.read_exact(&mut head).unwrap();

        let len = u16::from_be_bytes([head[3], head[4]]) as usize;
        let mut hello = vec![0u8; len];
        stream.read_exact(&mut hello).unwrap();

        let _ = sender.send(hello);
    });

    (addr, receiver)
}

/// The ALPN protocols the ClientHello handshake message `hello` offers,
/// `None` when it carries no ALPN extension (RFC 7301 section 3.1).
fn alpn_offered(hello: &[u8]) -> Option<Vec<String>> {
    let u16_at = |at: usize| u16::from_be_bytes([hello[at], hello[at + 1]]) as usize;

    let mut at = 4 + 2 + 32;
    at += 1 + hello[at] as usize;
    at += 2 + u16_at(at);
    at += 1 + hello[at] as usize;

    let end = at + 2 + u16_at(at);
    at += 2;

    while at < end {
        let kind = u16_at(at);
        let len = u16_at(at + 2);
        let data = &hello[at + 4..at + 4 + len];
        at += 4 + len;

        if kind != 0x0010 {
            continue;
        }

        let mut names = Vec::new();
        let mut name = 2;

        while name < data.len() {
            let len = data[name] as usize;
            let bytes = &data[name + 1..name + 1 + len];
            names.push(String::from_utf8_lossy(bytes).into_owned());
            name += 1 + len;
        }

        return Some(names);
    }

    None
}

/// An account naming no `alpn`, or an empty list, sends no ALPN
/// extension; one naming its own offers that list alone.
#[test]
fn an_account_without_alpn_offers_none() {
    for (alpn, offered) in [
        ("", None),
        ("alpn = []", None),
        ("alpn = [\"h2\"]", Some(vec![String::from("h2")])),
    ] {
        let dir = TempDir::new().unwrap();
        let (addr, hello) = start_client_hello_catcher();
        let lines =
            format!("client-id = \"c\"\nendpoints.token = \"https://{addr}/token\"\n{alpn}");
        let (config, _) = write_config(dir.path(), "a", &lines, STALE);

        let _ = ortie(&config, &["token", "refresh"]);

        let hello = hello.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(alpn_offered(&hello), offered, "{alpn}");
    }
}
