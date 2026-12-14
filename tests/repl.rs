//! # REPL
//!
//! End-to-end coverage of a piped REPL session, driving the real binary
//! over stdin and stdout.

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
};

use serde_json::{Value, from_str};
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

/// The account the sessions run on: a device account whose endpoints
/// point at a closed port, its token stored as `at-test`.
const DEVICE_ACCOUNT: &str = "client-id = \"c\"\ngrant = \"device\"\nendpoints.device-authorization = \"http://127.0.0.1:1/devicecode\"\nendpoints.token = \"http://127.0.0.1:1/token\"";

/// The token the sessions start from.
const TOKEN: &str = r#"{"access_token":"at-test","token_type":"Bearer"}"#;

/// Writes the [`DEVICE_ACCOUNT`] configuration holding [`TOKEN`].
fn write_device_config(dir: &Path) -> (PathBuf, PathBuf) {
    write_config(dir, "device", DEVICE_ACCOUNT, TOKEN)
}

/// A piped `--json` session prints every result and every failure on
/// stdout as one JSON object per line, and keeps going after each
/// failure.
///
/// The device authorization endpoint points at a closed port, so `auth get`
/// fails without a server, and an unknown subcommand fails at parsing, coded
/// `usage-invalid` and stripped of clap's `error: ` prefix.
#[test]
fn piped_json_session_prints_errors_on_stdout() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let input = b"token show\ntoken frobnicate\nauth get\ntoken show\nquit\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    assert!(out.status.success(), "{out:?}");

    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<Value> = stdout.lines().map(|line| from_str(line).unwrap()).collect();

    assert_eq!(lines.len(), 4, "stdout: {stdout}");
    assert_eq!(lines[0]["accessToken"], "at-test");
    let refused = lines[1]["error"].as_str().unwrap();
    assert_eq!(lines[1]["code"], "usage-invalid", "stdout: {stdout}");
    assert!(refused.contains("frobnicate"), "{refused}");
    assert!(!refused.starts_with("error:"), "{refused}");
    assert!(lines[2]["error"].is_string(), "stdout: {stdout}");
    assert_eq!(lines[2]["code"], Value::Null, "stdout: {stdout}");
    assert_eq!(lines[3]["accessToken"], "at-test");

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("rror"), "stderr: {stderr}");
}

/// A refresh whose storage write fails still leaves the session on the
/// tokens the server issued: a server rotating refresh tokens has
/// already invalidated the stored one.
#[test]
fn a_failed_refresh_write_keeps_the_issued_token_in_session() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    thread::spawn(move || {
        let Some(Ok(mut stream)) = listener.incoming().next() else {
            return;
        };

        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];

        // NOTE: the refresh body is small, so the head and the body
        // arrive before the answer is needed; read until the client
        // waits.
        while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
        }

        let body =
            r#"{"access_token":"at-fresh","token_type":"Bearer","refresh_token":"rt-rotated"}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
    });

    let dir = TempDir::new().unwrap();
    let token = dir.path().join("token.json");
    fs::write(
        &token,
        r#"{"access_token":"at-stale","token_type":"Bearer","refresh_token":"rt-old"}"#,
    )
    .unwrap();
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            r#"
[accounts.rotating]
default = true
client-id = "c"
endpoints.token = "http://{addr}/token"
storage.read.command = ["cat", "{t}"]
storage.write.command = ["false"]
"#,
            t = token.display()
        ),
    )
    .unwrap();

    let input = b"token refresh\ntoken show\nquit\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<Value> = stdout.lines().map(|line| from_str(line).unwrap()).collect();

    assert_eq!(lines.len(), 2, "stdout: {stdout}");
    assert!(lines[0]["error"].is_string(), "stdout: {stdout}");
    assert_eq!(lines[1]["accessToken"], "at-fresh", "stdout: {stdout}");
}

/// A line is split as a shell splits it: a quoted word is one argument
/// without its quotes, and a quote left open fails that line only.
#[test]
fn lines_are_split_as_a_shell_splits_them() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let input = b"token \"show\"\nauth resume 'dc-test\ntoken show\nquit\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    assert!(out.status.success(), "{out:?}");

    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<Value> = stdout.lines().map(|line| from_str(line).unwrap()).collect();

    assert_eq!(lines.len(), 3, "stdout: {stdout}");
    assert_eq!(lines[0]["accessToken"], "at-test");
    let error = lines[1]["error"].as_str().unwrap_or_default();
    assert!(error.contains("quote is not closed"), "stdout: {stdout}");
    assert_eq!(lines[2]["accessToken"], "at-test");
}

/// Runs a piped text session over `input` on an account whose read
/// storage command counts its runs, returning the output and the count.
fn run_counted_session(input: &[u8]) -> (Output, usize) {
    let dir = TempDir::new().unwrap();
    let token = dir.path().join("token.json");
    fs::write(&token, TOKEN).unwrap();
    let reads = dir.path().join("reads");
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            r#"
[accounts.device]
default = true
{DEVICE_ACCOUNT}
storage.read.command = ["sh", "-c", "echo read >> '{r}'; cat '{t}'"]
storage.write.command = ["tee", "{t}"]
"#,
            r = reads.display(),
            t = token.display()
        ),
    )
    .unwrap();

    let out = ortie_with_input(&config, &["repl"], input);

    let reads = fs::read_to_string(reads).unwrap_or_default();
    (out, reads.lines().count())
}

/// A piped session, the way an application keeps one alive, renders no
/// prompt and reads storage once for all its commands.
#[test]
fn a_piped_session_has_no_prompt_and_reads_storage_once() {
    let (out, reads) = run_counted_session(b"token show\ntoken show\ntoken inspect\nquit\n");

    assert!(out.status.success(), "{out:?}");
    assert_eq!(reads, 1, "{out:?}");

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.matches("at-test").count(), 2, "stdout: {stdout}");

    let output = format!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(!output.contains("ortie>"), "output: {output}");
}

/// A line's `--json` switches that line to JSON, the next ones staying
/// on the session's text output.
#[test]
fn a_line_json_flag_applies_to_that_line() {
    let (out, _) = run_counted_session(b"token inspect --json\ntoken show\nquit\n");

    assert!(out.status.success(), "{out:?}");

    let stdout = String::from_utf8(out.stdout).unwrap();
    let mut lines = stdout.lines();
    let inspect: Value = from_str(lines.next().unwrap()).unwrap();
    assert_eq!(inspect["tokenType"], "Bearer", "stdout: {stdout}");
    assert_eq!(lines.next(), Some("at-test"), "stdout: {stdout}");
}

/// The JSON values a piped `--json` session printed on stdout.
fn json_lines(stdout: &[u8]) -> Vec<Value> {
    let stdout = String::from_utf8_lossy(stdout);
    stdout
        .lines()
        .map(|line| from_str(line).unwrap_or_else(|err| panic!("{err}: {line}")))
        .collect()
}

/// A flag the session fixed when it started is refused by name rather
/// than as an unexpected argument, and the session goes on.
#[test]
fn a_session_flag_on_a_line_is_refused_by_name() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let input = b"token show -a other\ntoken show --config=x.toml\ntoken show --log-level debug\ntoken show\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    assert!(out.status.success(), "{out:?}");

    let lines = json_lines(&out.stdout);
    assert_eq!(lines.len(), 4, "{lines:?}");

    for (line, flag) in lines.iter().zip(["-a", "--config", "--log-level"]) {
        let error =
            format!("Cannot set `{flag}` inside a session, start a new session with it instead");
        assert_eq!(line["error"], error, "{lines:?}");
    }

    assert_eq!(lines[3]["accessToken"], "at-test");
}

/// A `#` line is a comment, and a subcommand prefix is inferred as on
/// the command line.
#[test]
fn a_comment_line_is_skipped_and_prefixes_are_inferred() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let input = b"# token frobnicate\n  # auth get\ntok sh\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    assert!(out.status.success(), "{out:?}");

    let lines = json_lines(&out.stdout);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["accessToken"], "at-test");
}

/// The help is no failure: a `--json` session prints it on stderr, so
/// stdout keeps one JSON value per line, and a text one on stdout. Its
/// usage line names the binary, as on the command line.
#[test]
fn the_help_goes_to_stderr_in_a_json_session() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let out = ortie_with_input(&config, &["--json", "repl"], b"token --help\ntoken show\n");

    assert!(out.status.success(), "{out:?}");

    let lines = json_lines(&out.stdout);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["accessToken"], "at-test");

    let usage = "\nUsage: ortie token [OPTIONS] <COMMAND>\n";
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(usage), "stderr: {stderr}");

    let out = ortie_with_input(&config, &["repl"], b"help token show\n");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let usage = "\nUsage: ortie token show [OPTIONS]\n";
    assert!(stdout.contains(usage), "stdout: {stdout}");
}

/// A line is any command of the binary, the account ones included, run
/// over the session's account: `account check` reads the storage again,
/// printing its events then its result.
#[test]
fn a_line_takes_the_whole_grammar() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let input = b"account list\naccount check\naccount show\ncompletion bash\ntoken show\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    assert!(out.status.success(), "{out:?}");

    let mut lines = json_lines(&out.stdout);
    let n = lines
        .iter()
        .filter(|line| line.get("event").is_some())
        .count();
    let events: Vec<Value> = lines.drain(1..1 + n).collect();
    assert_eq!(lines.len(), 5, "{lines:?}");

    let checks = lines[1]["checks"].as_array().unwrap();
    assert_eq!(events.len(), checks.len(), "{events:?}");
    for (event, check) in events.iter().zip(checks) {
        assert_eq!(event["event"], "check-finished", "{events:?}");
        assert_eq!(event["account"], "device", "{events:?}");
        assert_eq!(event["check"], check["check"], "{events:?}");
    }

    assert_eq!(lines[0]["accounts"][0]["name"], "device", "{lines:?}");
    assert_eq!(lines[1]["account"], "device", "{lines:?}");
    assert_eq!(lines[1]["checks"][0]["check"], "storage", "{lines:?}");
    assert_eq!(lines[1]["checks"][0]["ok"], true, "{lines:?}");
    assert_eq!(lines[1]["checks"][1]["check"], "token", "{lines:?}");
    assert_eq!(lines[2]["account"]["name"], "device", "{lines:?}");
    assert_eq!(lines[2]["account"]["grant"], "device", "{lines:?}");
    assert_eq!(lines[3]["shell"], "bash", "{lines:?}");
    let script = lines[3]["script"].as_str().unwrap_or_default();
    assert!(script.contains("ortie"), "{lines:?}");
    assert_eq!(lines[4]["accessToken"], "at-test");
}

/// A session never nests: pimalaya-cli refuses a `repl` or `mcp` line,
/// coded `usage-invalid`, before Ortie runs anything.
#[test]
fn a_nested_session_is_refused_coded() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let input = b"repl\nmcp --allow-write\ntoken show\n";
    let out = ortie_with_input(&config, &["--json", "repl"], input);

    assert!(out.status.success(), "{out:?}");

    let lines = json_lines(&out.stdout);
    assert_eq!(lines.len(), 3, "{lines:?}");

    for line in &lines[..2] {
        assert_eq!(line["code"], "usage-invalid", "{lines:?}");
        assert_eq!(line["error"], "Cannot start a session inside a session");
    }

    assert_eq!(lines[2]["accessToken"], "at-test");
}

/// A `--version` line prints the version the command line prints.
#[test]
fn a_version_line_prints_the_version() {
    let dir = TempDir::new().unwrap();
    let (config, _) = write_device_config(dir.path());

    let out = ortie_with_input(&config, &["repl"], b"-V\n");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let version = format!("ortie {}\n", env!("CARGO_PKG_VERSION"));

    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout, version);
}
