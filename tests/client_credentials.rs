//! # Client credentials grants
//!
//! The two headless grants, driving the real binary against a local mock
//! authorization server: silent re-acquisition on expiry, a first
//! acquisition, the certificate renewal hint and a refused client. The
//! mock waits on the owner's question Q6 of the two-level-tests change.

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use serde_json::{Value, from_slice, from_str};
use tempfile::TempDir;

/// Deterministic 2048-bit test key, the RustCrypto pkcs8 crate's
/// rsa2048-priv.pem example (mirrors the io-oauth test fixture).
const KEY_PEM: &str = "-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC2xCxRXxCmqvKC
xj7b4kJDoXDz+iYzvUgzY39Hyk9vNuA6XSnvwxkayA85DYdLOeMPQU/Owfyg7YHl
R+3CzTgsdvYckBiXPbn6U3lyp8cB9rd+CYLfwV/AGSfuXnzZS09Zn/BwE6fIKBvf
Ity8mtfKu3xDEcmC9Y7bchOtRVizMiZtdDrtgZLRiEytuLFHOaja2mbclwgG2ces
RQyxPQ18V1+xmFNPxhvEG8DwV04OATDHu7+9/cn2puLj4q/xy+rIm6V4hFKNVc+w
gyeh6MifTgA88oiOkzJB2daVvLus3JC0Tj4JX6NwWOolsT9eKVy+rG3oOKuMUK9h
4piXW4cvAgMBAAECggEAfsyDYsDtsHQRZCFeIvdKudkboGkAcAz2NpDlEU2O5r3P
uy4/lhRpKmd6CD8Wil5S5ZaOZAe52XxuDkBk+C2gt1ihTxe5t9QfX0jijWVRcE9W
5p56qfpjD8dkKMBtJeRV3PxVt6wrT3ZkP97T/hX/eKuyfmWsxKrQvfbbJ+9gppEM
XEoIXtQydasZwdmXoyxu/8598tGTX25gHu3hYaErXMJ8oh+B0smcPR6gjpDjBTqw
m++nJN7w0MOjwel0DA2fdhJqFJ7Aqn2AeCBUhCVNlR2wfEz5H7ZFTAlliP1ZJNur
6zWcogJSaNAE+dZus9b3rcETm61A8W3eY54RZHN2wQKBgQDcwGEkLU6Sr67nKsUT
ymW593A2+b1+Dm5hRhp+92VCJewVPH5cMaYVem5aE/9uF46HWMHLM9nWu+MXnvGJ
mOQi7Ny+149Oz9vl9PzYrsLJ0NyGRzypvRbZ0jjSH7Xd776xQ8ph0L1qqNkfM6CX
eQ6WQNvJEIXcXyY0O6MTj2stZwKBgQDT8xR1fkDpVINvkr4kI2ry8NoEo0ZTwYCv
Z+lgCG2T/eZcsj79nQk3R2L1mB42GEmvaM3XU5T/ak4G62myCeQijbLfpw5A9/l1
ClKBdmR7eI0OV3eiy4si480mf/cLTzsC06r7DhjFkKVksDGIsKpfxIFWsHYiIUJD
vRIn76fy+QKBgQDOaLesGw0QDWNuVUiHU8XAmEP9s5DicF33aJRXyb2Nl2XjCXhh
fi78gEj0wyQgbbhgh7ZU6Xuz1GTn7j+M2D/hBDb33xjpqWPE5kkR1n7eNAQvLibj
06GtNGra1rm39ncIywlOYt7p/01dZmmvmIryJV0c6O0xfGp9hpHaNU0S2wKBgCX2
5ZRCIChrTfu/QjXA7lhD0hmAkYlRINbKeyALgm0+znOOLgBJj6wKKmypacfww8oa
sLxAKXEyvnU4177fTLDvxrmO99ulT1aqmaq85TTEnCeUfUZ4xRxjx4x84WhyMbTI
61h65u8EgMuvT8AXPP1Yen5nr1FfubnedREYOXIpAoGAMZlUBtQGIHyt6uo1s40E
DF+Kmhrggn6e0GsVPYO2ghk1tLNqgr6dVseRtYwnJxpXk9U6HWV8CJl5YLFDPlFx
mH9FLxRKfHIwbWPh0//Atxt1qwjy5FpILpiEUcvkeOEusijQdFbJJLZvbO0EjYU/
Uz4xpoYU8cPObY7JmDznKvc=
-----END PRIVATE KEY-----
";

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

/// The fake DER certificate bytes whose x5t thumbprint is the known
/// constant asserted by the io-oauth test suite.
const CERT_DER: &[u8] = b"example-cert-der";

/// One captured token endpoint request: raw head and form body.
struct CapturedRequest {
    head: String,
    body: String,
}

/// Starts a mock token endpoint answering every POST with the given
/// status and body, capturing each request for later assertions.
fn start_mock(status: u16, response: &str) -> (SocketAddr, Arc<Mutex<Vec<CapturedRequest>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let requests_t = Arc::clone(&requests);
    let response = response.to_owned();

    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut raw = Vec::new();
            let mut buf = [0u8; 8192];

            let (head, mut body) = loop {
                let Ok(n) = stream.read(&mut buf) else {
                    break (String::new(), Vec::new());
                };
                if n == 0 {
                    break (String::from_utf8_lossy(&raw).into_owned(), Vec::new());
                }
                raw.extend_from_slice(&buf[..n]);

                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&raw[..pos]).into_owned();
                    let body = raw[pos + 4..].to_vec();
                    break (head, body);
                }
            };

            let content_length: usize = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(str::trim)
                        .map(str::to_owned)
                })
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);

            while body.len() < content_length {
                let Ok(n) = stream.read(&mut buf) else { break };
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&buf[..n]);
            }

            requests_t.lock().unwrap().push(CapturedRequest {
                head,
                body: String::from_utf8_lossy(&body).into_owned(),
            });

            let resp = format!(
                "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                response.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    thread::sleep(Duration::from_millis(20));

    (addr, requests)
}

/// Writes a config bound to the mock token endpoint and file-backed
/// storage, returning the config and token file paths.
fn write_cc_config(dir: &Path, addr: SocketAddr, grant_lines: &str) -> (PathBuf, PathBuf) {
    let lines = format!(
        "client-id = \"app-id\"\n{grant_lines}\nendpoints.token = \"http://{addr}/token\"\nscopes = [\"https://graph.microsoft.com/.default\"]"
    );

    write_config(dir, "cc", &lines, "")
}

/// Seeds the storage file with an already expired token.
fn seed_expired_token(token: &Path) {
    fs::write(
        token,
        r#"{"access_token":"at-stale","token_type":"Bearer","expires_in":3600,"issued_at":1000}"#,
    )
    .unwrap();
}

/// The successful token response the mock server answers with.
const TOKEN_RESPONSE: &str =
    r#"{"access_token":"at-fresh","token_type":"Bearer","expires_in":3600}"#;

#[test]
fn token_show_reacquires_an_expired_client_credentials_token() {
    let (addr, requests) = start_mock(200, TOKEN_RESPONSE);
    let dir = TempDir::new().unwrap();
    let (config, token) = write_cc_config(
        dir.path(),
        addr,
        "grant = \"client-credentials\"\nclient-secret.raw = \"s3cret\"",
    );
    seed_expired_token(&token);

    let out = ortie(&config, &["token", "show", "--auto-refresh"]);
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("at-fresh"), "{stdout}");

    let stored = stored(&token);
    assert_eq!(stored["access_token"], "at-fresh");
    assert!(stored["refresh_token"].is_null());

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].body.contains("grant_type=client_credentials"),
        "{}",
        requests[0].body
    );
    assert!(
        requests[0]
            .head
            .to_ascii_lowercase()
            .contains("authorization: basic"),
        "client secret must ride as Basic auth; head: {}",
        requests[0].head
    );
}

#[test]
fn token_show_acquires_when_storage_is_empty() {
    let (addr, requests) = start_mock(200, TOKEN_RESPONSE);
    let dir = TempDir::new().unwrap();
    let (config, token) = write_cc_config(
        dir.path(),
        addr,
        "grant = \"client-credentials\"\nclient-secret.raw = \"s3cret\"",
    );

    let out = ortie(&config, &["token", "show", "--auto-refresh"]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("at-fresh"));

    let stored = stored(&token);
    assert_eq!(stored["access_token"], "at-fresh");
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[test]
fn invalid_client_on_the_jwt_kind_hints_certificate_renewal() {
    let (addr, _requests) = start_mock(
        400,
        r#"{"error":"invalid_client","error_description":"AADSTS700027: client assertion failed signature validation"}"#,
    );
    let dir = TempDir::new().unwrap();

    let key = dir.path().join("key.pem");
    fs::write(&key, KEY_PEM).unwrap();
    let cert = dir.path().join("cert.der");
    fs::write(&cert, CERT_DER).unwrap();

    let (config, _token) = write_cc_config(
        dir.path(),
        addr,
        &format!(
            "grant = \"client-credentials-jwt\"\nclient-key = \"{}\"\nclient-cert = \"{}\"",
            key.display(),
            cert.display()
        ),
    );

    let out = ortie(&config, &["auth", "get"]);
    assert!(!out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("(code invalid_client)"), "{stdout}");
    assert!(
        stdout.contains("The certificate credential may be expired and need renewal"),
        "{stdout}"
    );
}

/// A client secret the server refuses as `invalid_client` is coded
/// `client-invalid`, its message naming the code as the server spelled it.
#[test]
fn invalid_client_is_coded_client_invalid() {
    let (addr, _requests) = start_mock(401, r#"{"error":"invalid_client"}"#);
    let dir = TempDir::new().unwrap();
    let (config, token) = write_cc_config(
        dir.path(),
        addr,
        "grant = \"client-credentials\"\nclient-secret.raw = \"s3cret\"",
    );

    let failure = json_failure(&ortie(&config, &["--json", "auth", "get"]));

    assert_eq!(failure["code"], "client-invalid", "{failure}");
    let message = "Issue access token error (code invalid_client)";
    assert_eq!(failure["error"], message, "{failure}");
    assert!(fs::read_to_string(token).unwrap().is_empty());
}
