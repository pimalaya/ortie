//! # Microsoft live suite
//!
//! The binary against Entra. `anonymous` runs the public client of the
//! README.md Graph account and made-up secrets, touching no account.
//! `credentialed` runs a confidential registration of the test tenant,
//! read from `ORTIE_MICROSOFT_TENANT_ID`, `ORTIE_MICROSOFT_CLIENT_ID` and
//! `ORTIE_MICROSOFT_CLIENT_SECRET`, the JWT kind from
//! `ORTIE_MICROSOFT_CLIENT_KEY` and `ORTIE_MICROSOFT_CLIENT_CERT` (PEM) or
//! their `_FILE` paths.
//!
//! Run with `cargo test --test microsoft -- --ignored`. A failure never
//! shows a token: the credentialed assertions print stderr and the exit
//! code only.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
#[cfg(unix)]
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

use serde_json::{Value, from_slice, from_str};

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

/// The environment variable `name`, an empty value counting as unset,
/// since a workflow maps a missing secret to an empty one.
fn env_var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// [`env_var`], failing the test with the variable to set when unset.
fn require_env(name: &str) -> String {
    env_var(name).unwrap_or_else(|| panic!("set {name} to run this test"))
}

/// The file the `{name}_FILE` variable names, or else the content of
/// `name` written to a file of `dir` only the owner reads.
fn env_file(dir: &Path, name: &str) -> Option<PathBuf> {
    if let Some(path) = env_var(&format!("{name}_FILE")) {
        return Some(PathBuf::from(path));
    }

    let content = env_var(name)?;
    let path = dir.join(name.to_lowercase());
    fs::write(&path, content).unwrap();

    #[cfg(unix)]
    fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();

    Some(path)
}

mod anonymous {
    use std::{
        fs,
        io::{BufRead, BufReader, Read, Write},
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };

    use serde_json::{Value, from_slice, from_str, json};
    use tempfile::TempDir;

    use crate::{json_failure, ortie, readme_account, write_config};

    /// The device authorization endpoint of the README account's tenant.
    const DEVICE_AUTHORIZATION: &str =
        "https://login.microsoftonline.com/common/oauth2/v2.0/devicecode";

    /// A token the server never issued.
    const MADE_UP: &str = r#"{"access_token":"made-up","token_type":"Bearer"}"#;

    /// Writes the README's Graph account on the device grant, its storage
    /// empty.
    fn write_device_account(dir: &Path) -> (PathBuf, PathBuf) {
        let section = readme_account("microsoft-graph", &[]);
        let lines = format!(
            "{section}grant = \"device\"\nendpoints.device-authorization = \"{DEVICE_AUTHORIZATION}\""
        );
        write_config(dir, "microsoft", &lines, "")
    }

    #[test]
    #[ignore = "requires network and --ignored"]
    fn device_auth_get_json() {
        let dir = TempDir::new().unwrap();
        let (config, token) = write_device_account(dir.path());

        let out = ortie(&config, &["--json", "auth", "get"]);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{stdout}");

        let json: Value = from_slice(&out.stdout).unwrap();
        for key in ["deviceCode", "userCode", "verificationUri"] {
            assert!(json[key].is_string(), "no {key} in {json}");
        }

        assert_eq!(fs::read_to_string(token).unwrap(), "");
    }

    /// A handed-off text sign-in prints the code to enter and the resume
    /// to run once authorized, its options ended by `--` before the
    /// quoted device code.
    #[test]
    #[ignore = "requires network and --ignored"]
    fn device_auth_get_text_prints_the_resume() {
        let dir = TempDir::new().unwrap();
        let (config, token) = write_device_account(dir.path());

        let out = ortie(&config, &["auth", "get"]);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{stdout}");

        let resume = stdout.lines().find(|line| line.contains(" auth resume "));
        let resume = resume.unwrap_or_else(|| panic!("no resume line: {stdout}"));
        let (_, code) = resume.split_once(" auth resume -- '").unwrap();
        assert!(code.len() > 1 && code.ends_with('\''), "{resume}");

        assert_eq!(fs::read_to_string(token).unwrap(), "");
    }

    /// `ortie mcp` starts a device flow on the README account: the tool
    /// answers the user code to show and the flow stays pending, the
    /// device code never printed.
    #[test]
    #[ignore = "requires network and --ignored"]
    fn mcp_device_auth_get_stays_pending() {
        let dir = TempDir::new().unwrap();
        let (config, token) = write_device_account(dir.path());

        let mut child = Command::new(env!("CARGO_BIN_EXE_ortie"))
            .args(["-c", config.to_str().unwrap(), "mcp", "--allow-write"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut printed = String::new();

        let mut call = |id: u64, name: &str| -> Value {
            let params = json!({ "name": name, "arguments": {} });
            let request =
                json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params });
            writeln!(stdin, "{request}").unwrap();

            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            printed.push_str(&line);

            let response: Value = from_str(&line).unwrap_or_else(|err| panic!("{err}: {line}"));
            response["result"]["structuredContent"].clone()
        };

        let get = call(1, "auth_get");
        assert_eq!(get["kind"], "device", "{get}");
        assert!(get["userCode"].is_string(), "{get}");
        assert!(get["verificationUri"].is_string(), "{get}");
        assert!(get.get("deviceCode").is_none(), "{get}");

        let status = call(2, "auth_status");
        assert_eq!(status["status"], "pending", "{status}");

        drop(call);
        drop(stdin);
        stdout.read_to_string(&mut printed).unwrap();
        assert!(child.wait().unwrap().success(), "{printed}");
        assert!(!printed.contains("device_code"), "{printed}");

        assert_eq!(fs::read_to_string(token).unwrap(), "");
    }

    #[test]
    #[ignore = "requires network and --ignored"]
    fn client_credentials_rejected() {
        let dir = TempDir::new().unwrap();
        let client_id = readme_account("microsoft-graph", &[])
            .lines()
            .find_map(|line| line.strip_prefix("client-id = "))
            .unwrap()
            .to_owned();
        let lines = format!(
            "grant = \"client-credentials\"\nclient-id = {client_id}\nclient-secret.raw = \"made-up\"\nendpoints.token = \"https://login.microsoftonline.com/pimalaya.onmicrosoft.com/oauth2/v2.0/token\"\nscopes = [\"https://graph.microsoft.com/.default\"]"
        );
        let (config, token) = write_config(dir.path(), "microsoft", &lines, "");

        let error = json_failure(&ortie(&config, &["--json", "auth", "get"]));

        let message = error["error"].as_str().unwrap_or_default();
        assert!(message.contains("(code invalid_client)"), "{error}");
        assert_eq!(error["code"], "client-invalid", "{error}");
        assert_eq!(fs::read_to_string(token).unwrap(), "");
    }

    /// `account check` on the README account reaches every endpoint its
    /// grant uses: each answers a `HEAD` carrying no credential with an
    /// HTTP status, the made-up token stored never being sent.
    #[test]
    #[ignore = "requires network and --ignored"]
    fn account_check_reaches_every_endpoint() {
        let dir = TempDir::new().unwrap();
        let (config, _) = {
            let section = readme_account("microsoft-graph", &[]);
            write_config(dir.path(), "microsoft", &section, MADE_UP)
        };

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

mod credentialed {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Output,
        time::{SystemTime, UNIX_EPOCH},
    };

    use tempfile::TempDir;

    use crate::{KEY_PEM, env_file, json_failure, ortie, require_env, stored, write_config};

    /// A token the server never issued, expired since 1970.
    const EXPIRED: &str =
        r#"{"access_token":"expired","token_type":"Bearer","expires_in":3600,"issued_at":1000}"#;

    /// Writes a client credentials account of the test registration,
    /// authenticated by `credential`, returning the config and token
    /// paths.
    fn write_account(dir: &Path, grant: &str, credential: &str) -> (PathBuf, PathBuf) {
        let tenant = require_env("ORTIE_MICROSOFT_TENANT_ID");
        let client_id = require_env("ORTIE_MICROSOFT_CLIENT_ID");
        let lines = format!(
            "grant = \"{grant}\"\nclient-id = \"{client_id}\"\n{credential}\nendpoints.token = \"https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token\"\nscopes = [\"https://graph.microsoft.com/.default\"]"
        );

        write_config(dir, "microsoft", &lines, "")
    }

    /// Writes the account authenticated by the client secret, which
    /// reaches the binary through `printenv`.
    fn write_secret_account(dir: &Path) -> (PathBuf, PathBuf) {
        require_env("ORTIE_MICROSOFT_CLIENT_SECRET");
        let credential =
            "client-secret.command = [\"printenv\", \"ORTIE_MICROSOFT_CLIENT_SECRET\"]";
        write_account(dir, "client-credentials", credential)
    }

    /// Writes the account authenticated by a JWT signed with `key`,
    /// naming `certificate`.
    fn write_jwt_account(dir: &Path, key: &Path, certificate: &Path) -> (PathBuf, PathBuf) {
        let credential = format!(
            "client-key = \"{}\"\nclient-cert = \"{}\"",
            key.display(),
            certificate.display()
        );
        write_account(dir, "client-credentials-jwt", &credential)
    }

    /// Runs `token show`, failing on stderr and the exit code only, and
    /// returns the token it printed.
    fn token_show(config: &Path) -> String {
        let out = ortie(config, &["token", "show"]);
        assert!(out.status.success(), "{}", failure(&out));
        String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
    }

    /// What a failed run shows: its exit code and stderr, never stdout,
    /// which holds the token on success.
    fn failure(out: &Output) -> String {
        let stderr = String::from_utf8_lossy(&out.stderr);
        format!("exit {:?}, stderr: {stderr}", out.status.code())
    }

    /// Whether `token` holds the access token `shown`, issued within the
    /// last minute.
    fn holds_fresh(token: &Path, shown: &str) -> bool {
        let stored = stored(token);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let issued_at = stored["issued_at"].as_u64().unwrap_or_default();
        stored["access_token"] == shown && now.as_secs().abs_diff(issued_at) < 60
    }

    #[test]
    #[ignore = "requires Microsoft credentials and --ignored"]
    fn client_credentials_token_show() {
        let dir = TempDir::new().unwrap();
        let (config, token) = write_secret_account(dir.path());

        let shown = token_show(&config);
        assert!(holds_fresh(&token, &shown), "the token is not stored");

        let snapshot = fs::read(&token).unwrap();
        let again = token_show(&config);
        assert!(again == shown, "a valid token is not served again");
        assert!(fs::read(&token).unwrap() == snapshot, "storage was written");

        fs::write(&token, EXPIRED).unwrap();
        let fresh = token_show(&config);
        assert!(fresh != "expired", "the expired token is served");
        assert!(holds_fresh(&token, &fresh), "the token is not acquired");
    }

    #[test]
    #[ignore = "requires Microsoft credentials and --ignored"]
    fn client_credentials_jwt_token_show() {
        let dir = TempDir::new().unwrap();
        let key = env_file(dir.path(), "ORTIE_MICROSOFT_CLIENT_KEY");
        let certificate = env_file(dir.path(), "ORTIE_MICROSOFT_CLIENT_CERT");
        let (Some(key), Some(certificate)) = (key, certificate) else {
            panic!("set ORTIE_MICROSOFT_CLIENT_KEY and ORTIE_MICROSOFT_CLIENT_CERT");
        };
        let (config, token) = write_jwt_account(dir.path(), &key, &certificate);

        let shown = token_show(&config);
        assert!(holds_fresh(&token, &shown), "the token is not stored");

        // A second mint signs a new assertion, which Entra must accept.
        let out = ortie(&config, &["token", "refresh"]);
        assert!(out.status.success(), "{}", failure(&out));
    }

    #[test]
    #[ignore = "requires Microsoft credentials and --ignored"]
    fn client_credentials_jwt_renewal_hint() {
        let dir = TempDir::new().unwrap();
        let key = dir.path().join("key.pem");
        fs::write(&key, KEY_PEM).unwrap();
        let certificate = dir.path().join("certificate.der");
        fs::write(&certificate, b"unregistered-certificate").unwrap();
        let (config, token) = write_jwt_account(dir.path(), &key, &certificate);

        let error = json_failure(&ortie(&config, &["--json", "auth", "get"]));

        let message = error["error"].as_str().unwrap_or_default();
        assert!(message.contains("(code invalid_client)"), "{error}");
        assert_eq!(error["code"], "client-invalid", "{error}");

        let sources = error["sources"].as_array().unwrap();
        let hint = "The certificate credential may be expired and need renewal";
        assert!(sources.iter().any(|source| source == hint), "{error}");
        assert_eq!(fs::read_to_string(token).unwrap(), "");
    }
}
