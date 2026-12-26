//! # Token refresh command
//!
//! The `token refresh` subcommand, making the stored access token fresh
//! again, and the per-grant decision of how that is done.

use anyhow::{Context, Error, Result};
use clap::Parser;
use io_http::coroutine::HttpSendError;
use log::info;
use pimalaya_cli::printer::Printer;
use secrecy::{ExposeSecret, SecretBox};

use io_oauth::{
    client::{Oauth20Run, error::Oauth20ClientError},
    rfc6749::{
        issue_access_token::{Oauth20AccessTokenErrorCode, Oauth20AccessTokenSuccessParams},
        refresh_access_token::Oauth20AccessTokenRefreshParams,
    },
};

use crate::{
    account::Account,
    app::App,
    auth::get::{client_credentials_error, request_client_credentials_token},
    config::GrantConfig,
    error::{self, ErrorCode},
    token::issued::TokenIssuedOutput,
};

/// How an expired token gets fresh again, decided per grant.
///
/// The client credentials grants issue no refresh token, so theirs is a
/// silent re-acquisition. Every other grant exchanges its refresh
/// token, or keeps the stored one when none exists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefreshAction {
    /// Exchange the refresh token against the token endpoint.
    Refresh,
    /// Re-run the configured client credentials grant.
    Reacquire,
    /// Nothing to do: no refresh token and no re-runnable grant.
    Keep,
}

/// Decides how an expired token gets fresh again: re-acquisition on the
/// client credentials kinds, exchange where a refresh token exists.
pub fn refresh_action(grant: GrantConfig, has_refresh_token: bool) -> RefreshAction {
    if grant.is_client_credentials() {
        RefreshAction::Reacquire
    } else if has_refresh_token {
        RefreshAction::Refresh
    } else {
        RefreshAction::Keep
    }
}

/// Refresh the current access token.
///
/// Fails when the refresh token is missing or expired, which leaves
/// `auth get` and a new authorization flow as the way out. A client
/// credentials account re-runs its grant instead, since it was never
/// issued a refresh token.
///
/// Prints the receipt {account, expiresIn, withRefreshToken} and exits 0,
/// or 1 on a failure.
#[derive(Debug, Parser)]
pub struct TokenRefreshCommand;

impl TokenRefreshCommand {
    /// Refreshes the token as the account's grant requires, then
    /// reports the new expiry.
    pub fn execute(self, printer: &mut impl Printer, account: &mut Account) -> Result<()> {
        let token = match refresh_action(account.grant, true) {
            RefreshAction::Reacquire => Self::reacquire(account)?,
            _ => {
                let token = account.resolve_token()?;

                let Some(refresh_token) = token.refresh_token else {
                    return Err(error::coded(
                        ErrorCode::TokenMissing,
                        "Missing refresh token",
                    ));
                };

                Self::refresh(account, refresh_token)?
            }
        };

        printer.out(TokenIssuedOutput::refreshed(&account.name, &token))
    }

    /// Re-runs the client credentials grant and persists what it issues.
    ///
    /// The JWT kind mints a fresh assertion on every run, and nothing
    /// but the token response is ever stored.
    pub fn reacquire(account: &mut Account) -> Result<Oauth20AccessTokenSuccessParams> {
        info!("re-running the client credentials grant");

        match request_client_credentials_token(account)? {
            Ok(res) => account.write_to_storage(res),
            Err(res) => Err(client_credentials_error(
                account.grant,
                "Refresh access token error",
                res,
            )),
        }
    }

    /// Exchanges the refresh token against the token endpoint and
    /// persists the outcome.
    ///
    /// The previous refresh token is kept when the server omits a
    /// rotated one, or the account would lose the only one it has.
    pub fn refresh(
        account: &mut Account,
        refresh_token: SecretBox<str>,
    ) -> Result<Oauth20AccessTokenSuccessParams> {
        let Some(token_endpoint) = account.token_endpoint.clone() else {
            return Err(error::endpoint_missing("endpoints.token"));
        };

        info!("refreshing access token at {token_endpoint}");

        let mut app = App::with_terminal(&account.net);

        let mut session = account.oauth_session(token_endpoint);
        session.client_secret = account.client_secret(&mut app)?;

        let sent = refresh_token.clone();

        let params = Oauth20AccessTokenRefreshParams {
            client_id: account.client_id.clone(),
            client_secret: None,
            refresh_token,
            scopes: account.scopes.iter().map(Into::into).collect(),
        };

        let res = match app.oauth20_access_token_refresh(&mut session, params) {
            Ok(res) => res,
            Err(err) if is_connect_error(&err) => {
                return Err(Error::from(err).context("Refresh access token error"));
            }
            Err(err) => return Err(err.into()),
        };

        match res {
            Ok(mut res) => {
                if res.refresh_token.is_none() {
                    res.refresh_token = account.resolve_token()?.refresh_token;
                }

                // NOTE: the server may have rotated the refresh token,
                // the old one then being dead: a failed write loses the
                // grant, which the error says.
                account.write_to_storage(res).context(
                    "Store refreshed access token error, run `auth get` if the next refresh fails",
                )
            }
            Err(res) if res.error == Oauth20AccessTokenErrorCode::InvalidGrant => {
                if let Some(stored) = stored_elsewhere(account, &sent) {
                    return Ok(stored);
                }

                Err(error::oauth_error(
                    "Refresh access token error",
                    &res.error,
                    res.error_description,
                    res.error_uri,
                    None,
                ))
            }
            Err(res) => Err(error::oauth_error(
                "Refresh access token error",
                &res.error,
                res.error_description,
                res.error_uri,
                None,
            )),
        }
    }
}

/// Whether `err` is a connection that could not be opened, which the
/// refresh names as its own failure.
fn is_connect_error(err: &Oauth20ClientError) -> bool {
    matches!(err.http_send_error(), Some(HttpSendError::Connect(_)))
}

/// The token another process stored since `sent` was read, when the
/// storage now holds a refresh token other than `sent`.
///
/// A server refusing `sent` as `invalid_grant` may have rotated it for a
/// concurrent refresh of the same account, whose result is then taken,
/// and kept for the session, rather than reported as a lost grant.
fn stored_elsewhere(
    account: &mut Account,
    sent: &SecretBox<str>,
) -> Option<Oauth20AccessTokenSuccessParams> {
    let stored = account.read_storage().ok()?;
    let stored_refresh = stored.refresh_token.as_ref().map(|t| t.expose_secret());

    if !rotated_elsewhere(sent.expose_secret(), stored_refresh) {
        return None;
    }

    info!("refresh token rotated by another process, taking the stored token");
    account.token = Some(stored.clone());
    Some(stored)
}

/// Whether the store, holding the refresh token `stored`, was written by
/// another process since `sent` was read from it: its refresh token is
/// another than the one the server refused, or it holds none.
fn rotated_elsewhere(sent: &str, stored: Option<&str>) -> bool {
    stored != Some(sent)
}

#[cfg(test)]
mod tests {
    use crate::{
        config::GrantConfig,
        token::refresh::{RefreshAction, refresh_action, rotated_elsewhere},
    };

    #[test]
    fn client_credentials_kinds_reacquire_even_with_a_stored_refresh_token() {
        assert_eq!(
            refresh_action(GrantConfig::ClientCredentials, false),
            RefreshAction::Reacquire
        );
        assert_eq!(
            refresh_action(GrantConfig::ClientCredentialsJwt, false),
            RefreshAction::Reacquire
        );
        assert_eq!(
            refresh_action(GrantConfig::ClientCredentials, true),
            RefreshAction::Reacquire
        );
    }

    #[test]
    fn interactive_grants_refresh_only_with_a_refresh_token() {
        assert_eq!(
            refresh_action(GrantConfig::AuthorizationCode, true),
            RefreshAction::Refresh
        );
        assert_eq!(
            refresh_action(GrantConfig::Device, true),
            RefreshAction::Refresh
        );
        assert_eq!(
            refresh_action(GrantConfig::AuthorizationCode, false),
            RefreshAction::Keep
        );
    }

    /// A refused refresh token still in the store is a refusal; another
    /// one, or none, means another process refreshed first.
    #[test]
    fn a_store_holding_another_refresh_token_was_rotated_elsewhere() {
        assert!(!rotated_elsewhere("rt-stale", Some("rt-stale")));
        assert!(rotated_elsewhere("rt-stale", Some("rt-rotated")));
        assert!(rotated_elsewhere("rt-stale", None));
    }
}
