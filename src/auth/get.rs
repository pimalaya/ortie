//! # Auth get command
//!
//! The `auth get` subcommand, initiating a new OAuth 2.0 grant flow and
//! completing it whenever the shell it runs in allows.
//!
//! The headless grants complete here in one shot. The interactive ones
//! either capture the redirection themselves or hand off to
//! [`crate::auth::resume`], whose exchange this module shares.

use std::{
    borrow::Cow,
    collections::BTreeSet,
    fmt, fs,
    io::{IsTerminal, Write, stdout},
    process,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use anyhow::{Context, Error, Result, anyhow, bail};
use base64_codec::codec::{Base64Alphabet, Base64Codec};
use clap::Parser;
use pimalaya_cli::{
    duration::friendly,
    fields::Fields,
    printer::Printer,
    sanitize,
    shell::quote,
    signal::{EXIT_SIGNALED, Shutdown},
};
use schemars::JsonSchema;
use secrecy::ExposeSecret;
use serde::{Serialize, Serializer};
use url::{Host, Url};

use io_oauth::{
    client::{Oauth20Run, redirect::oauth20_redirect_await_on},
    rfc6749::{
        auth_request::Oauth20AuthRequestParams,
        client_credentials::Oauth20ClientCredentialsRequestParams,
        issue_access_token::{
            Oauth20AccessTokenErrorCode, Oauth20AccessTokenErrorParams,
            Oauth20AccessTokenSuccessParams,
        },
        state::Oauth20State,
    },
    rfc7523::{
        assertion::{Oauth20JwtBearerClaims, Oauth20JwtBearerKey, x5t_from_der},
        client_auth::Oauth20JwtBearerClientCredentialsRequestParams,
    },
    rfc7636::pkce::{
        Oauth20PkceCodeChallenge, Oauth20PkceCodeChallengeMethod, Oauth20PkceCodeVerifier,
    },
    rfc8628::auth::{Oauth20DeviceAuthRequestParams, Oauth20DeviceAuthSuccessParams},
};

use crate::{
    account::{Account, bind_loopback},
    app::App,
    auth::{disclosure::AuthDisclosure, resume::AuthResumeCommand},
    config::{GrantConfig, PkceConfig},
    error,
    token::issued::TokenIssuedOutput,
};

/// How often the interactive wait for the redirection checks whether a
/// termination signal asked it to stop.
const SHUTDOWN_POLL: Duration = Duration::from_millis(100);

/// Initiate a new OAuth 2.0 grant from scratch.
///
/// Runs the grant configured on the account: `authorization-code`,
/// `device`, `client-credentials` or `client-credentials-jwt`.
///
/// Interactive shells complete the flow, while non-interactive ones and
/// `--json` hand off to `auth listen` or `auth resume`. The client
/// credentials kinds complete headlessly in one shot.
///
/// A handoff prints the authorization request {authorizationUri, state,
/// pkceCodeVerifier, redirectUri} or the device request {deviceCode,
/// userCode, verificationUri, verificationUriComplete, expiresIn,
/// interval}; a token issued in-process prints the receipt {account,
/// expiresIn, withRefreshToken}.
///
/// An account on Pimalaya's Google application first shows what Google
/// data it reaches and asks to agree, which --agree-data-use gives
/// beforehand. Exits 0, 130 when a signal interrupts an interactive wait,
/// or 1 on a failure, coded agreement-missing when the disclosure was not
/// agreed to.
#[derive(Debug, Parser)]
pub struct AuthGetCommand {
    /// Agree to the Google data disclosure of Pimalaya's application.
    ///
    /// Pimalaya's Google application gives the token access to your Gmail
    /// messages, labels and sending addresses, your Google calendars and
    /// events, your Google contacts and labels, and your Google task lists
    /// and tasks, used only to carry out your own actions on this device,
    /// with no Pimalaya server (https://pimalaya.org/privacy/). Without
    /// this flag, a terminal is asked, and any other run fails coded
    /// agreement-missing. Other accounts ignore it.
    #[arg(long)]
    pub agree_data_use: bool,
}

impl AuthGetCommand {
    /// Runs the account's grant and completes it into a stored access
    /// token, interactive shells chaining into resume.
    ///
    /// The `invocation` starts the `auth listen` and `auth resume`
    /// commands printed when the flow hands off, the binary with the `-c`
    /// and `-a` it ran with (see [`invocation`]).
    /// An interactive wait for the redirection interrupted by a termination
    /// signal prints the `auth resume` handoff and exits 130 when
    /// `interrupt_handoff` is set; otherwise the signal ends the process as
    /// it would without Ortie.
    ///
    /// [`invocation`]: pimalaya_cli::shell::invocation
    pub fn execute(
        self,
        printer: &mut impl Printer,
        account: &mut Account,
        invocation: &str,
        interrupt_handoff: bool,
    ) -> Result<()> {
        let disclosure = AuthDisclosure::of(&account.client_id, account.grant, &account.scopes);

        if let Some(disclosure) = disclosure {
            disclosure.obtain(self.agree_data_use, printer.is_json())?;
        }

        if account.grant == GrantConfig::Device {
            return execute_device(printer, account, invocation);
        }

        if account.grant.is_client_credentials() {
            return execute_client_credentials(printer, account);
        }

        let interactive = stdout().is_terminal();

        let (redirect_uri, listener) = account.redirection()?;

        let AuthorizationRequest {
            uri: auth_uri,
            state,
            pkce: pkce_code_challenge,
        } = authorization_request(account, &redirect_uri)?;

        let authorization_uri = AuthorizationUri {
            authorization_uri: &auth_uri,
            state: &state,
            pkce_code_verifier: pkce_code_challenge
                .as_ref()
                .map(|challenge| &challenge.verifier),
            redirect_uri: &redirect_uri,
            interactive,
        };

        // NOTE: JSON stays a clean structured object carrying the state,
        // the verifier and the redirect URI, so only the human output
        // appends the ready-to-run listen and resume commands.
        if printer.is_json() || !interactive {
            printer.out(AuthGetOutput::Authorization(&authorization_uri))?;

            if !printer.is_json() {
                println!();
                print_handoff(
                    invocation,
                    &state,
                    pkce_code_challenge.as_ref().map(|c| &c.verifier),
                    &redirect_uri,
                    is_loopback_redirect(&redirect_uri),
                );
            }

            return Ok(());
        }

        println!("{authorization_uri}");

        // NOTE: a redirection the listener cannot bind dead-ends in the
        // browser, so hand off rather than bind a listener that would
        // fail on an unknown scheme with no host and no inferable port.
        if !is_loopback_redirect(&redirect_uri) {
            println!();
            println!(
                "Ortie cannot capture the redirection {} automatically.",
                redirect_uri.as_str(),
            );
            print_handoff(
                invocation,
                &state,
                pkce_code_challenge.as_ref().map(|c| &c.verifier),
                &redirect_uri,
                false,
            );

            return Ok(());
        }

        println!("Wait for redirection…");

        let listener = match listener {
            Some(listener) => Ok(listener),
            None => bind_loopback(&redirect_uri).map(|(_, listener)| listener),
        };

        let redirected = listener.and_then(|listener| {
            if !interrupt_handoff {
                return Ok(oauth20_redirect_await_on(
                    &listener,
                    &redirect_uri,
                    Some(&state),
                )?);
            }

            let shutdown = Shutdown::install()?;
            let (sender, receiver) = mpsc::channel();
            let uri = redirect_uri.clone().into_owned();
            let expected = state.clone();

            thread::spawn(move || {
                let redirected = oauth20_redirect_await_on(&listener, &uri, Some(&expected));
                let _ = sender.send(redirected);
            });

            loop {
                match receiver.recv_timeout(SHUTDOWN_POLL) {
                    Ok(redirected) => break Ok(redirected?),
                    Err(RecvTimeoutError::Timeout) if !shutdown.is_requested() => continue,
                    Err(RecvTimeoutError::Timeout) => {
                        println!();
                        println!("Interrupted before the redirection arrived.");
                        print_handoff(
                            invocation,
                            &state,
                            pkce_code_challenge.as_ref().map(|c| &c.verifier),
                            &redirect_uri,
                            false,
                        );

                        let _ = stdout().flush();
                        process::exit(EXIT_SIGNALED);
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        break Err(anyhow!("The redirection listener stopped"));
                    }
                }
            }
        });

        let redirected_uri = match redirected {
            Ok(redirected_uri) => redirected_uri,
            // NOTE: the listener could not bind or accept, so fall back
            // to the manual flow instead of aborting the whole grant.
            Err(err) => {
                println!();
                println!("Ortie could not capture the redirection automatically ({err}).");
                print_handoff(
                    invocation,
                    &state,
                    pkce_code_challenge.as_ref().map(|c| &c.verifier),
                    &redirect_uri,
                    false,
                );

                return Ok(());
            }
        };

        let cmd = AuthResumeCommand {
            input: redirected_uri.to_string(),
            state: Some(state),
            pkce: pkce_code_challenge.map(|pkce| pkce.verifier),
            redirect_uri: Some(redirect_uri.into_owned()),
            handoff: None,
        };

        cmd.execute(printer, account)
    }
}

/// An authorization request ready to send: the URL to open, with the
/// state and the PKCE challenge the redirect is checked against.
pub(crate) struct AuthorizationRequest {
    /// The authorization URL, opened in a browser.
    pub uri: Url,
    /// The generated CSRF state.
    pub state: Oauth20State,
    /// The generated PKCE challenge, `None` when the account turns PKCE
    /// off.
    pub pkce: Option<Oauth20PkceCodeChallenge>,
}

/// Builds the account's authorization request redirecting to
/// `redirect_uri`, with a fresh state and PKCE challenge.
pub(crate) fn authorization_request(
    account: &Account,
    redirect_uri: &Url,
) -> Result<AuthorizationRequest> {
    let Some(authorization_endpoint) = &account.authorization_endpoint else {
        return Err(error::endpoint_missing("endpoints.authorization"));
    };

    // NOTE: re-encode the random state in URL-safe base64 so it
    // round-trips through the redirect URI without escaping.
    let state = Oauth20State::default();
    let state = base64_url(state.expose());
    let state = Oauth20State::try_from(state.as_bytes())?;

    let pkce = match account.pkce {
        PkceConfig::S256 => Some(Oauth20PkceCodeChallenge::default()),
        PkceConfig::Plain => Some(Oauth20PkceCodeChallenge {
            method: Oauth20PkceCodeChallengeMethod::Plain,
            verifier: Oauth20PkceCodeVerifier::default(),
        }),
        PkceConfig::Off => None,
    };

    let uri = Oauth20AuthRequestParams {
        client_id: account.client_id.as_str().into(),
        redirect_uri: Some(Cow::from(redirect_uri.as_str())),
        scope: BTreeSet::from_iter(account.scopes.iter().map(Into::into)),
        state: Some(Cow::Borrowed(&state)),
        pkce_code_challenge: pkce.as_ref().map(Cow::Borrowed),
        resource: account.resources.iter().map(Into::into).collect(),
        extras: account
            .extras
            .iter()
            .map(|(key, value)| (key.as_str().into(), value.as_str().into()))
            .collect(),
    }
    .build_url(authorization_endpoint);

    Ok(AuthorizationRequest { uri, state, pkce })
}

/// Prints the commands finishing the flow by hand, filled with its state,
/// its redirect URI and, under PKCE, its code verifier: `auth listen`
/// first when `listen` is set, then `auth resume`.
///
/// The values are attached to their flag with `=` and quoted:
/// a verifier or a state can begin with `-` and be read as a flag, and
/// the quotes keep the shell from expanding a leading `~`. The redirect
/// URI is printed even when it was generated: the code exchange must
/// repeat the one the authorization request carried.
fn print_handoff(
    invocation: &str,
    state: &Oauth20State,
    pkce: Option<&Oauth20PkceCodeVerifier>,
    redirect_uri: &Url,
    listen: bool,
) {
    let state = quote(&String::from_utf8_lossy(state.expose()));
    let mut flags = format!("--state={state}");

    if let Some(verifier) = pkce {
        let verifier = quote(&String::from_utf8_lossy(verifier.expose()));
        flags.push_str(&format!(" --pkce={verifier}"));
    }

    let redirect_uri = quote(redirect_uri.as_str());
    flags.push_str(&format!(" --redirect-uri={redirect_uri}"));

    let resume = "copy the URL your browser was redirected to, then run the resume subcommand:";

    if listen {
        println!("Before authorizing, start the listener catching the redirection:");
        println!();
        println!("  {invocation} auth listen {flags}");
        println!();
        println!("Or, once authorized, {resume}");
    } else {
        println!("Once authorized, {resume}");
    }

    println!();
    println!("  {invocation} auth resume {flags} <REDIRECTED_URI>");
}

/// Whether the local listener can service the redirection, which means
/// an http URL on a loopback host.
///
/// Anything else, an https URL the plain HTTP listener cannot serve, a
/// remote host or a private-use scheme, dead-ends in the browser, so the
/// flow finishes by hand through `auth resume`.
pub(crate) fn is_loopback_redirect(uri: &Url) -> bool {
    let http_scheme = uri.scheme() == "http";
    let loopback_host = match uri.host() {
        Some(Host::Domain(domain)) => domain == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };

    http_scheme && loopback_host
}

/// Printable handoff of `auth get`, one variant per interactive grant.
///
/// The two grants hand back different things, and one type relates them
/// so the command describes itself with a single JSON Schema. Its
/// `Display` delegates to the variant, which owns the rendering.
#[derive(JsonSchema, Serialize)]
#[serde(untagged)]
pub enum AuthGetOutput<'a> {
    /// The authorization-code handoff, opened in a browser.
    Authorization(&'a AuthorizationUri<'a>),
    /// The device-authorization handoff, entered on another device.
    Device(&'a DeviceAuthorization),
    /// The token the grant issued in-process: the client credentials grant,
    /// or an interactive grant once its redirection or polling completed.
    Issued(TokenIssuedOutput),
}

impl fmt::Display for AuthGetOutput<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(view) => view.fmt(f),
            Self::Device(view) => view.fmt(f),
            Self::Issued(issued) => issued.fmt(f),
        }
    }
}

/// Printable outcome of the flow initiation: the authorization URI,
/// with the state and PKCE verifier needed to resume it later.
#[derive(JsonSchema, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizationUri<'a> {
    /// The composed authorization URI to open in a browser.
    #[schemars(with = "String")]
    authorization_uri: &'a Url,
    /// The generated CSRF state, to pass back to auth resume.
    #[serde(serialize_with = "serialize_state")]
    #[schemars(with = "String")]
    state: &'a Oauth20State,
    /// The generated PKCE code verifier, to pass back to auth resume.
    #[serde(serialize_with = "serialize_pkce_code_verifier")]
    #[schemars(with = "Option<String>")]
    pkce_code_verifier: Option<&'a Oauth20PkceCodeVerifier>,
    /// The redirect URI the authorization request carries, which the code
    /// exchange repeats.
    #[schemars(with = "String")]
    redirect_uri: &'a Url,
    /// Whether the flow was initiated from an interactive shell, which
    /// only words the text form.
    #[serde(skip)]
    #[schemars(skip)]
    interactive: bool,
}

/// Serializes the CSRF state as its UTF-8 string form.
pub fn serialize_state<S: Serializer>(state: &Oauth20State, s: S) -> Result<S::Ok, S::Error> {
    let state = String::from_utf8_lossy(state.expose());
    s.serialize_str(&state)
}

/// Serializes the PKCE code verifier as its UTF-8 string form.
pub fn serialize_pkce_code_verifier<S: Serializer>(
    verifier: &Option<&Oauth20PkceCodeVerifier>,
    s: S,
) -> Result<S::Ok, S::Error> {
    match verifier {
        Some(verifier) => {
            let verifier = String::from_utf8_lossy(verifier.expose());
            s.serialize_str(&verifier)
        }
        None => s.serialize_none(),
    }
}

impl fmt::Display for AuthorizationUri<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut fields = Fields::default();

        if !self.interactive {
            fields.push("State", String::from_utf8_lossy(self.state.expose()));

            if let Some(verifier) = &self.pkce_code_verifier {
                fields.push("PKCE verifier", String::from_utf8_lossy(verifier.expose()));
            }
        }

        fields.push("Redirect URI", self.redirect_uri);

        writeln!(f, "{fields}")?;
        writeln!(f, "Open the link in your browser to authorize:")?;
        writeln!(f)?;
        writeln!(f, "  {}", self.authorization_uri)
    }
}

/// Requests a device and user code, then polls the token endpoint when
/// the shell is interactive and hands off to `auth resume` otherwise.
fn execute_device(
    printer: &mut impl Printer,
    account: &mut Account,
    invocation: &str,
) -> Result<()> {
    let interactive = stdout().is_terminal();
    let (token_endpoint, device) = request_device_authorization(account)?;

    let view = DeviceAuthorization {
        device_code: device.device_code.expose_secret().to_owned(),
        user_code: device.user_code.clone(),
        verification_uri: device.verification_uri.clone(),
        verification_uri_complete: device.verification_uri_complete.clone(),
        expires_in: device.lifetime().as_secs(),
        interval: device.poll_interval().as_secs(),
        interactive,
    };

    if printer.is_json() || !interactive {
        printer.out(AuthGetOutput::Device(&view))?;
        if !printer.is_json() {
            println!();
            println!("Once authorized, run:");
            println!();
            println!("  {}", resume_line(invocation, &view.device_code));
        }
        return Ok(());
    }

    println!("{view}");
    println!("Waiting for authorization…");
    let issued = complete_device_token_poll(account, &token_endpoint, &device)?;
    printer.out(AuthGetOutput::Issued(issued))
}

/// Requests a device and user code from the account's device
/// authorization endpoint, returning them with the token endpoint they
/// are later exchanged at.
pub(crate) fn request_device_authorization(
    account: &mut Account,
) -> Result<(Url, Oauth20DeviceAuthSuccessParams)> {
    let Some(device_endpoint) = account.device_authorization_endpoint.clone() else {
        return Err(error::endpoint_missing("endpoints.device-authorization"));
    };
    let Some(token_endpoint) = account.token_endpoint.clone() else {
        return Err(error::endpoint_missing("endpoints.token"));
    };

    let params = Oauth20DeviceAuthRequestParams {
        client_id: account.client_id.as_str().into(),
        scope: BTreeSet::from_iter(account.scopes.iter().map(|s| Cow::from(s.as_str()))),
    };

    let mut app = App::with_terminal(&account.net);

    let mut session = account.oauth_session(token_endpoint.clone());
    session.client_secret = account.client_secret(&mut app)?;

    let device = match app.oauth20_device_auth_request(&mut session, &device_endpoint, params)? {
        Ok(device) => device,
        Err(res) => {
            return Err(error::oauth_error(
                "Device authorization error",
                &res.error,
                res.error_description,
                res.error_uri,
                None,
            ));
        }
    };

    Ok((token_endpoint, device))
}

/// Polls the token endpoint until the device grant completes, then
/// stores the token.
pub(crate) fn complete_device_token_poll(
    account: &mut Account,
    token_endpoint: &Url,
    device: &Oauth20DeviceAuthSuccessParams,
) -> Result<TokenIssuedOutput> {
    let mut app = App::with_terminal(&account.net);

    let mut session = account.oauth_session(token_endpoint.clone());
    session.client_secret = account.client_secret(&mut app)?;

    // NOTE: the outer Result is the transport, the inner one the token
    // body the server answered with.
    match app.oauth20_device_access_token_await(&mut session, device) {
        Ok(Ok(res)) => report_token_issued(account, &res),
        Ok(Err(res)) => Err(error::oauth_error(
            "Issue access token error",
            &res.error,
            res.error_description,
            res.error_uri,
            None,
        )),
        Err(err) => Err(err.into()),
    }
}

/// Lifetime of a freshly minted JWT client assertion.
///
/// Short by design: the assertion only needs to survive one token
/// request, and a narrow window limits replay.
const JWT_ASSERTION_VALIDITY: Duration = Duration::from_secs(600);

/// Runs the client credentials grant in one shot, with no browser, no
/// user code and no resume, then persists like the interactive grants.
fn execute_client_credentials(printer: &mut impl Printer, account: &mut Account) -> Result<()> {
    match request_client_credentials_token(account)? {
        Ok(res) => {
            let issued = report_token_issued(account, &res)?;
            printer.out(AuthGetOutput::Issued(issued))
        }
        Err(res) => Err(client_credentials_error(
            account.grant,
            "Issue access token error",
            res,
        )),
    }
}

/// Exchanges the configured client credentials against the token
/// endpoint and returns the raw token response.
///
/// The plain kind authenticates with Basic auth from the client secret,
/// the JWT kind with a freshly minted assertion. Shared by `auth get`
/// and the re-acquisition a refresh runs.
pub(crate) fn request_client_credentials_token(
    account: &mut Account,
) -> Result<Result<Oauth20AccessTokenSuccessParams, Oauth20AccessTokenErrorParams>> {
    let Some(token_endpoint) = account.token_endpoint.clone() else {
        return Err(error::endpoint_missing("endpoints.token"));
    };

    let mut app = App::with_terminal(&account.net);
    let mut session = account.oauth_session(token_endpoint);

    if account.grant == GrantConfig::ClientCredentialsJwt {
        let Some(key_path) = account.client_key.clone() else {
            bail!("Missing client-key in the account config");
        };

        // NOTE: everything is re-derived at every mint, so a renewed
        // certificate is picked up with no restart and the assertion,
        // which is never stored, lives only for this request.
        let pem = fs::read_to_string(&key_path)
            .with_context(|| format!("Read client key from {}", key_path.display()))?;
        let key = Oauth20JwtBearerKey::from_pkcs8_pem(&pem).or_else(|_| {
            Oauth20JwtBearerKey::from_pkcs1_pem(&pem)
                .context("Parse client key as a PKCS#8 or PKCS#1 PEM private key")
        })?;

        let x5t = match &account.client_certificate {
            None => None,
            Some(path) => {
                let bytes = fs::read(path)
                    .with_context(|| format!("Read client certificate from {}", path.display()))?;
                Some(x5t_from_der(&certificate_der(bytes)?))
            }
        };

        let claims = assertion_claims(&account.client_id);

        let assertion = session.jwt_bearer_assertion_sign(
            &key,
            claims,
            x5t.as_deref(),
            JWT_ASSERTION_VALIDITY,
        )?;

        // NOTE: the assertion authenticates the client, so the secret
        // stays unset: the Basic header it would produce conflicts with
        // the assertion.
        let params = Oauth20JwtBearerClientCredentialsRequestParams {
            client_id: Some(account.client_id.as_str().into()),
            scope: account.scopes.iter().map(Into::into).collect(),
            client_assertion: assertion,
        };

        let res = app.oauth20_jwt_bearer_client_credentials_request(&mut session, params)?;

        Ok(res)
    } else {
        session.client_secret = account.client_secret(&mut app)?;

        let params = Oauth20ClientCredentialsRequestParams {
            scope: account.scopes.iter().map(Into::into).collect(),
        };

        let res = app.oauth20_client_credentials_request(&mut session, params)?;

        Ok(res)
    }
}

/// The claims ortie puts in a client assertion of `client_id`: the
/// client as issuer and subject, and a `jti` drawn at each call from the
/// CSRF state generator, in URL-safe base64, so no two assertions are
/// alike. The audience and the validity are set by the signing.
fn assertion_claims(client_id: &str) -> Oauth20JwtBearerClaims<'_> {
    let jti = base64_url(Oauth20State::default().expose());

    Oauth20JwtBearerClaims {
        iss: client_id.into(),
        sub: Some(client_id.into()),
        jti: Some(jti.into()),
        ..Default::default()
    }
}

/// The line a handed-off device flow prints for its resume: the
/// invocation's `auth resume`, its options ended by `--` so a device code
/// beginning with `-` is still read as the code, which is quoted.
fn resume_line(invocation: &str, device_code: &str) -> String {
    format!("{invocation} auth resume -- {}", quote(device_code))
}

/// The DER bytes of a PEM or DER encoded certificate, the PEM armor
/// being decoded when present.
fn certificate_der(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let Ok(text) = str::from_utf8(&bytes) else {
        return Ok(bytes);
    };

    if !text.contains("-----BEGIN") {
        return Ok(bytes);
    }

    let body: String = text
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .map(str::trim)
        .collect();

    // NOTE: the codec decodes leniently and never fails, so a body it
    // did not read clean is refused here.
    let mut der = Vec::new();
    if !Base64Codec::default().decode_vec(body.as_bytes(), &mut der) {
        bail!("Invalid base64 in PEM client certificate body");
    }

    Ok(der)
}

/// Encodes `bytes` in unpadded URL-safe base64, which survives a URI and
/// a JWT claim without escaping.
fn base64_url(bytes: &[u8]) -> String {
    let codec = Base64Codec {
        alphabet: Base64Alphabet::Url,
        pad: false,
        ..Base64Codec::default()
    };

    let mut encoded = Vec::new();
    codec.encode_vec(bytes, &mut encoded);

    // NOTE: the base64 alphabet is ASCII, so this never falls back.
    String::from_utf8(encoded).unwrap_or_default()
}

/// Maps a client credentials error response into the reported error.
///
/// A JWT-authenticated client rejected as invalid_client is hinted at
/// certificate renewal, that being the typical symptom of an expired or
/// revoked certificate credential.
pub(crate) fn client_credentials_error(
    grant: GrantConfig,
    action: &str,
    res: Oauth20AccessTokenErrorParams,
) -> Error {
    let Oauth20AccessTokenErrorParams {
        error,
        error_description,
        error_uri,
    } = res;

    let hint = (grant == GrantConfig::ClientCredentialsJwt
        && error == Oauth20AccessTokenErrorCode::InvalidClient)
        .then_some("The certificate credential may be expired and need renewal");

    error::oauth_error(action, &error, error_description, error_uri, hint)
}

/// Persists the token, shared by every grant that issues one, answering
/// the receipt its command prints.
pub(crate) fn report_token_issued(
    account: &mut Account,
    res: &Oauth20AccessTokenSuccessParams,
) -> Result<TokenIssuedOutput> {
    account.write_to_storage(res.clone())?;
    Ok(TokenIssuedOutput::issued(&account.name, res))
}

/// Printable device authorization response, carrying what a resume
/// handoff needs.
#[derive(JsonSchema, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAuthorization {
    /// The device code `auth resume` exchanges against the token
    /// endpoint.
    device_code: String,
    /// The code the user types on the verification page.
    user_code: String,
    /// The page the user enters the code on.
    verification_uri: String,
    /// The verification page with the code already in it, when the
    /// server offers one.
    verification_uri_complete: Option<String>,
    /// How long the device code stays valid, in seconds, an hour at
    /// most.
    expires_in: u64,
    /// The delay between two token endpoint polls, in seconds, kept
    /// between 1 and 60.
    interval: u64,
    /// Whether the flow was initiated from an interactive shell, which
    /// only words the text form.
    #[serde(skip)]
    #[schemars(skip)]
    interactive: bool,
}

impl fmt::Display for DeviceAuthorization {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut fields = Fields::default();
        let code = sanitize::text(&self.user_code);
        let uri = sanitize::text(&self.verification_uri);
        let complete = self
            .verification_uri_complete
            .as_deref()
            .map(sanitize::text);

        fields.push("User code", &code);
        fields.push("Verification URI", &uri);

        if let Some(complete) = &complete {
            fields.push("Complete URI", complete);
        }

        // NOTE: an interactive session polls in-process, so the device
        // code is nobody's to copy and stays hidden.
        if !self.interactive {
            fields.push("Device code", &self.device_code);
        }

        fields.push("Expires in", friendly(self.expires_in));
        fields.push("Polling interval", format!("{}s", self.interval));

        writeln!(f, "{fields}")?;

        match complete {
            Some(uri) => writeln!(f, "Open the link and check the code {code}:\n\n  {uri}"),
            None => writeln!(f, "Open the link and enter the code {code}:\n\n  {uri}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use base64_codec::codec::Base64Codec;

    use crate::auth::get::{assertion_claims, certificate_der, resume_line};

    /// The client is issuer and subject, the scope rides the request body
    /// rather than the claims, and each assertion draws its own URL-safe
    /// `jti`.
    #[test]
    fn each_assertion_names_the_client_with_a_fresh_jti() {
        let first = assertion_claims("app-id");
        let second = assertion_claims("app-id");

        assert_eq!(first.iss, "app-id");
        assert_eq!(first.sub.as_deref(), Some("app-id"));
        assert!(first.scope.is_empty());

        let jti = first.jti.as_deref().unwrap();
        let url_safe = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        assert!(!jti.is_empty() && jti.bytes().all(url_safe), "{jti}");
        assert_ne!(first.jti, second.jti);
    }

    /// A certificate reads as DER whether it was stored armored in PEM
    /// or bare.
    #[test]
    fn a_certificate_is_read_from_pem_or_der() {
        let der = b"example-cert-der".to_vec();
        assert_eq!(certificate_der(der.clone()).unwrap(), der);

        let mut body = Vec::new();
        Base64Codec::default().encode_vec(&der, &mut body);
        let body = String::from_utf8(body).unwrap();
        let pem = format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n");
        assert_eq!(certificate_der(pem.into_bytes()).unwrap(), der);

        let garbled = "-----BEGIN CERTIFICATE-----\n!!!!\n-----END CERTIFICATE-----\n";
        let err = certificate_der(garbled.as_bytes().to_vec()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Invalid base64 in PEM client certificate body"
        );
    }

    /// The printed resume ends its options with `--`, so a device code
    /// beginning with `-` is still read as the code.
    #[test]
    fn the_printed_resume_ends_its_options_before_the_code() {
        assert_eq!(
            resume_line("ortie -a work", "dc-test"),
            "ortie -a work auth resume -- 'dc-test'"
        );
        assert!(resume_line("ortie", "-dc-test").ends_with(" -- '-dc-test'"));
    }
}
