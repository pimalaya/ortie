//! # Account
//!
//! The `account` subcommand tree, listing the accounts a configuration
//! declares, showing one and checking one, and the flat runtime account,
//! built from the nested [`crate::config::AccountConfig`] by flattening
//! every `storage.*.command` into a field.
//!
//! Commands consume it and call its driver methods rather than walking
//! the config tree, so token storage has one entry point.

pub mod check;
pub mod list;
pub mod show;

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    io::Write,
    net::TcpListener,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;
use io_free::run::Run;
use io_net::connect::NetProfile;
use io_net_std::view::NetView;
use log::debug;
use pimalaya_cli::printer::Printer;
use pimalaya_config::{
    command::CommandConfig,
    net::{TlsConfig, view::profile_view},
    secret::{Secret, SecretResolver},
};
use secrecy::SecretString;
use url::{Host, Url};

use io_oauth::{
    client::Oauth20Session, rfc6749::issue_access_token::Oauth20AccessTokenSuccessParams,
};

use crate::{
    account::{check::AccountCheckCommand, list::AccountListCommand, show::AccountShowCommand},
    app::{App, NET_TIMEOUT},
    auth::get::is_loopback_redirect,
    cli::Session,
    config::{
        AccountConfig, EndpointsConfig, GrantConfig, PkceConfig, StorageConfig, StoragesConfig,
    },
    error::{self, ErrorCode},
};

/// The redirection bound when the account configures none.
pub const DEFAULT_REDIRECTION: &str = "http://127.0.0.1";

/// The failure of a storage holding no token.
pub const TOKEN_MISSING: &str = "No access token stored, run `auth get` to issue one";

/// Manage accounts defined in the TOML configuration file.
///
/// An account is an OAuth 2.0 client, its endpoints and the commands
/// storing its token. These subcommands list the accounts, show one and
/// check one; creating one means adding an `[accounts.<name>]` table, as
/// config.sample.toml shows.
#[derive(Debug, Subcommand)]
pub enum AccountCommand {
    #[command(visible_alias = "ls")]
    List(AccountListCommand),
    Show(AccountShowCommand),
    Check(AccountCheckCommand),
}

impl AccountCommand {
    /// Dispatches the account leaf: the list and the show read the
    /// configuration, the check runs over the session's account.
    pub fn execute(self, printer: &mut impl Printer, session: &mut Session) -> Result<()> {
        match self {
            Self::List(cmd) => cmd.execute(printer, session.config_paths),
            Self::Show(cmd) => cmd.execute(printer, session.config_paths, session.account_name),
            Self::Check(cmd) => cmd.execute(printer, session.account()?),
        }
    }
}

/// Flat, command-ready view of one OAuth 2.0 account.
#[derive(Debug)]
pub struct Account {
    /// The name of its `[accounts.<name>]` block.
    pub name: String,
    /// OAuth 2.0 client identifier.
    pub client_id: String,
    /// Optional OAuth 2.0 client secret.
    pub client_secret: Option<Secret>,
    /// Private key signing the JWT assertions, re-read at every mint.
    pub client_key: Option<PathBuf>,
    /// Certificate deriving the assertion `x5t` thumbprint, recomputed
    /// at every mint.
    pub client_certificate: Option<PathBuf>,
    /// OAuth 2.0 grant flow run by the auth commands.
    pub grant: GrantConfig,
    /// The `tls` table, which `account check` reports.
    pub tls: TlsConfig,
    /// ALPN identifiers offered during the TLS handshake, none when
    /// empty.
    pub alpn: Vec<String>,
    /// The network settings the exchanges run with, projected from the
    /// `tls` table, the proxy coming from the environment.
    pub net: Arc<NetView>,
    /// OAuth 2.0 scopes requested for the access token.
    pub scopes: Vec<String>,
    /// The RFC 8707 resource indicators the token is meant for.
    pub resources: Vec<String>,
    /// PKCE posture of the authorization code grant.
    pub pkce: PkceConfig,
    /// Extra parameters forwarded verbatim to the authorization request
    /// query.
    pub extras: HashMap<String, String>,
    /// Whether `token show` refreshes an expired token by itself.
    pub auto_refresh: bool,
    /// Authorization endpoint of the authorization code grant.
    pub authorization_endpoint: Option<Url>,
    /// Device authorization endpoint of the device grant (RFC 8628).
    pub device_authorization_endpoint: Option<Url>,
    /// Token endpoint shared by grants and refreshes.
    pub token_endpoint: Option<Url>,
    /// The revocation endpoint of `token revoke` (RFC 7009).
    pub revocation_endpoint: Option<Url>,
    /// Redirection endpoint registered with the provider.
    pub redirection_endpoint: Option<Url>,
    /// Command printing the stored token JSON on its stdout.
    pub read_storage_command: CommandConfig,
    /// Command receiving the token JSON on its stdin.
    pub write_storage_command: CommandConfig,
    /// Token resolved from storage, memoized for the session.
    pub token: Option<Oauth20AccessTokenSuccessParams>,
}

impl Account {
    /// Flattens the configuration `cfg` of the account `name`, projecting
    /// its `tls` table onto the network settings.
    pub fn new(name: String, cfg: AccountConfig) -> Result<Self> {
        let AccountConfig {
            client_id,
            client_secret,
            client_key,
            client_cert: client_certificate,
            grant,
            endpoints,
            tls,
            alpn,
            scopes,
            resources,
            pkce,
            extras,
            auto_refresh,
            storage,
            ..
        } = cfg;

        let EndpointsConfig {
            authorization,
            device_authorization,
            token,
            revocation,
            redirection,
        } = endpoints;

        let StoragesConfig {
            read: StorageConfig { command: read_cmd },
            write: StorageConfig { command: write_cmd },
        } = storage;

        let net = Arc::new(net_view(&tls)?);

        Ok(Self {
            name,
            client_id,
            client_secret,
            client_key,
            client_certificate,
            grant,
            tls,
            alpn,
            net,
            scopes,
            resources,
            pkce,
            extras,
            auto_refresh,
            authorization_endpoint: authorization,
            device_authorization_endpoint: device_authorization,
            token_endpoint: token,
            revocation_endpoint: revocation,
            redirection_endpoint: redirection,
            read_storage_command: read_cmd,
            write_storage_command: write_cmd,
            token: None,
        })
    }

    /// The OAuth session of the client at `token_endpoint`, with no secret
    /// yet, offering the account's ALPN identifiers, none when it names
    /// none.
    pub fn oauth_session(&self, token_endpoint: Url) -> Oauth20Session {
        let mut session = Oauth20Session::new(token_endpoint, self.client_id.as_str());
        session.http.alpn = self.alpn.clone();
        session
    }

    /// Resolves the client secret on `app`, running its command when it
    /// is one.
    pub fn client_secret(&self, app: &mut App<'_>) -> Result<Option<SecretString>> {
        let Some(secret) = &self.client_secret else {
            return Ok(None);
        };

        let secret = app.run(|io| secret.resolve(io))?;
        Ok(Some(secret))
    }

    /// Resolves the redirection URI, binding an ephemeral port for
    /// `http://127.0.0.1` when none is configured, or for a configured
    /// http loopback URI naming no port.
    ///
    /// The listener bound for the ephemeral port is returned with the URI,
    /// so a caller waiting for the redirect keeps the port it announces.
    pub fn redirection(&self) -> Result<(Cow<'_, Url>, Option<TcpListener>)> {
        let url = match self.redirection_endpoint.as_ref() {
            Some(url) if url.scheme() != "http" || url.port().is_some() => {
                return Ok((Cow::Borrowed(url), None));
            }
            Some(url) if !is_loopback_redirect(url) => return Ok((Cow::Borrowed(url), None)),
            Some(url) => url.clone(),
            None => DEFAULT_REDIRECTION.parse()?,
        };

        let (url, listener) = bind_loopback(&url)?;

        Ok((Cow::Owned(url), Some(listener)))
    }

    /// Resolves the account token, memoizing it so the read storage
    /// command runs once per session.
    pub fn resolve_token(&mut self) -> Result<Oauth20AccessTokenSuccessParams> {
        if let Some(token) = &self.token {
            return Ok(token.clone());
        }

        let token = self.read_storage()?;
        self.token = Some(token.clone());
        Ok(token)
    }

    /// Runs the read storage command and parses its stdout as the token
    /// response JSON, memoizing nothing.
    pub fn read_storage(&self) -> Result<Oauth20AccessTokenSuccessParams> {
        debug!("reading access token from storage");

        let output = process(&self.read_storage_command)
            .output()
            .context("Spawn command to read OAuth 2.0 access token")?;

        // NOTE: a lookup finding nothing prints nothing, exiting 0 or, as
        // secret-tool does, 1 without a word.
        let silent = output.status.success() || output.stderr.trim_ascii().is_empty();
        if silent && output.stdout.trim_ascii().is_empty() {
            return Err(error::coded(ErrorCode::TokenMissing, TOKEN_MISSING));
        }

        if !output.status.success() {
            let reason = failure_reason(&self.read_storage_command, &output);
            let command = &self.read_storage_command;
            let err = anyhow!("{reason}, run `{command}` yourself to see why");
            return Err(err.context("Read access token via command error"));
        }

        let res = Oauth20AccessTokenSuccessParams::try_from(output.stdout.as_slice())
            .context("Parse access token from command error")?;

        Ok(res)
    }

    /// Pipes the token response JSON to the write storage command.
    ///
    /// The local issuance time is stamped before the write, since no
    /// server reports one. The token is cached in memory before the
    /// write: a server rotating refresh tokens has invalidated the old
    /// one, so a failed write leaves a REPL session holding the new.
    pub fn write_to_storage(
        &mut self,
        mut res: Oauth20AccessTokenSuccessParams,
    ) -> Result<Oauth20AccessTokenSuccessParams> {
        debug!("writing access token to storage");

        res.issued_at = Some(now_secs());
        self.token = Some(res.clone());

        let json = String::try_from(&res)?.into_bytes();

        let mut child = process(&self.write_storage_command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Spawn command to save OAuth 2.0 access token")?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(&json)
                .context("Write access token to command stdin")?;
        }

        let output = child
            .wait_with_output()
            .context("Wait for save command to finish")?;

        if !output.status.success() {
            let reason = failure_reason(&self.write_storage_command, &output);
            let err = anyhow!("{reason}");
            return Err(err.context("Write access token via command error"));
        }

        Ok(res)
    }
}

/// Binds a listener for the loopback redirection `uri`, on an ephemeral
/// port when an http `uri` names none (RFC 8252 section 7.3), and
/// returns `uri` carrying the bound port.
pub fn bind_loopback(uri: &Url) -> Result<(Url, TcpListener)> {
    let port = loopback_port(uri)?;

    let listener = match uri.host() {
        Some(Host::Domain(domain)) => TcpListener::bind((domain, port)),
        Some(Host::Ipv4(ip)) => TcpListener::bind((ip, port)),
        Some(Host::Ipv6(ip)) => TcpListener::bind((ip, port)),
        None => bail!("Missing host in redirection {uri}"),
    }
    .with_context(|| format!("Bind the redirection listener {uri}"))?;

    let bound = listener.local_addr()?.port();
    let uri = with_bound_port(uri, port, bound)?;

    Ok((uri, listener))
}

/// The port to bind for the loopback redirection `uri`: the one it
/// names, 0 for an ephemeral one when an http `uri` names none (RFC 8252
/// section 7.3), else its scheme's known default.
fn loopback_port(uri: &Url) -> Result<u16> {
    match uri.port() {
        Some(port) => Ok(port),
        None if uri.scheme() == "http" => Ok(0),
        None => uri
            .port_or_known_default()
            .ok_or_else(|| anyhow!("Missing port in redirection {uri}")),
    }
}

/// `uri` carrying the `bound` port when `port` asked for an ephemeral
/// one, `uri` unchanged otherwise.
fn with_bound_port(uri: &Url, port: u16, bound: u16) -> Result<Url> {
    let mut uri = uri.clone();

    if port == 0 {
        uri.set_port(Some(bound))
            .map_err(|()| anyhow!("Cannot set port {bound} on redirection {uri}"))?;
    }

    Ok(uri)
}

/// Why the storage `command` failed: its trimmed stderr, or its program
/// and exit status when it wrote none, never its stdout, which holds the
/// token or echoes it.
fn failure_reason(command: &CommandConfig, output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);

    match stderr.trim() {
        "" => {
            let argv = command.argv();
            let program = argv.first().map(String::as_str).unwrap_or_default();
            format!("{program} failed with {}", output.status)
        }
        err => err.to_owned(),
    }
}

/// The process running the storage `command`, its program then its
/// arguments.
fn process(command: &CommandConfig) -> Command {
    let mut argv = command.argv().into_iter();
    let mut process = Command::new(argv.next().unwrap_or_default());
    process.args(argv);
    process
}

/// The network settings of the account's `tls` table: one profile, the
/// proxy of the environment, and each socket operation bounded by
/// [`NET_TIMEOUT`].
fn net_view(tls: &TlsConfig) -> Result<NetView> {
    let profile = profile_view(tls, None, &SecretResolver::new())?;

    Ok(NetView {
        profiles: BTreeMap::from([(NetProfile::default(), profile)]),
        connect_timeout: Some(NET_TIMEOUT),
        read_timeout: Some(NET_TIMEOUT),
        write_timeout: Some(NET_TIMEOUT),
        ..NetView::default()
    })
}

/// Current Unix epoch seconds, stamped as the local token issuance time.
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::{
        os::unix::process::ExitStatusExt,
        process::{ExitStatus, Output},
    };

    #[cfg(unix)]
    use pimalaya_config::command::CommandConfig;
    use pimalaya_config::net::TlsConfig;
    use url::Url;

    #[cfg(unix)]
    use crate::account::failure_reason;
    use crate::{
        account::{loopback_port, net_view, with_bound_port},
        app::NET_TIMEOUT,
    };

    fn url(uri: &str) -> Url {
        uri.parse().unwrap()
    }

    /// A server silent at any point, in its TLS handshake included, fails
    /// the exchange after [`NET_TIMEOUT`].
    #[test]
    fn a_view_bounds_each_socket_operation_by_the_timeout() {
        let view = net_view(&TlsConfig::default()).unwrap();

        assert_eq!(view.connect_timeout, Some(NET_TIMEOUT));
        assert_eq!(view.read_timeout, Some(NET_TIMEOUT));
        assert_eq!(view.write_timeout, Some(NET_TIMEOUT));
    }

    #[test]
    fn a_port_less_http_loopback_asks_for_an_ephemeral_port() {
        assert_eq!(loopback_port(&url("http://localhost")).unwrap(), 0);
        assert_eq!(loopback_port(&url("http://127.0.0.1/cb")).unwrap(), 0);
    }

    #[test]
    fn a_loopback_naming_its_port_keeps_it() {
        assert_eq!(
            loopback_port(&url("http://127.0.0.1:8080/cb")).unwrap(),
            8080
        );
    }

    #[test]
    fn another_scheme_takes_its_known_default_port() {
        assert_eq!(loopback_port(&url("https://localhost/cb")).unwrap(), 443);
        assert!(loopback_port(&url("org.example.app:/cb")).is_err());
    }

    #[test]
    fn an_ephemeral_port_is_written_into_the_redirection() {
        let uri = with_bound_port(&url("http://localhost"), 0, 49152).unwrap();
        assert_eq!(uri.as_str(), "http://localhost:49152/");
    }

    #[test]
    fn a_named_port_leaves_the_redirection_as_it_is() {
        let uri = url("http://127.0.0.1:8080/cb");
        assert_eq!(with_bound_port(&uri, 8080, 8080).unwrap(), uri);
    }

    /// A storage command echoing the token it was handed before it fails
    /// is reported by its program and exit status, never by that echo;
    /// what it wrote on stderr is reported instead when there is some.
    #[cfg(unix)]
    #[test]
    fn a_failed_storage_command_never_reports_its_stdout() {
        let command = CommandConfig::Argv {
            program: String::from("tee"),
            args: vec![String::from("token.json")],
        };
        let mut output = Output {
            status: ExitStatus::from_raw(1 << 8),
            stdout: b"{\"access_token\":\"at-fresh\"}".to_vec(),
            stderr: Vec::new(),
        };

        let reason = failure_reason(&command, &output);
        assert_eq!(reason, "tee failed with exit status: 1");

        output.stderr = b"  tee: token.json: Permission denied\n".to_vec();
        let reason = failure_reason(&command, &output);
        assert_eq!(reason, "tee: token.json: Permission denied");
    }
}
