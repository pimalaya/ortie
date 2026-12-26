//! # Token revoke command
//!
//! The `token revoke` subcommand, telling the authorization server the
//! stored token is no longer needed (RFC 7009).

use std::fmt;

use anyhow::Result;
use clap::Parser;
use io_oauth::{
    client::Oauth20Run,
    rfc6749::issue_access_token::Oauth20AccessTokenSuccessParams,
    rfc7009::revoke::{Oauth20TokenRevokeParams, Oauth20TokenTypeHint},
};
use pimalaya_cli::printer::Printer;
use schemars::JsonSchema;
use secrecy::ExposeSecret;
use serde::Serialize;

use crate::{account::Account, app::App, error};

/// Revoke the stored token at the authorization server.
///
/// Revokes the refresh token when one is stored, which ends the grant
/// behind it, else the access token. Storage is left as it is: the
/// revoked token no longer works, and the next `auth get` replaces it.
#[derive(Debug, Parser)]
pub struct TokenRevokeCommand;

impl TokenRevokeCommand {
    /// Revokes the stored token against `endpoints.revocation`, then
    /// reports which one went.
    pub fn execute(self, printer: &mut impl Printer, account: &mut Account) -> Result<()> {
        let Some(endpoint) = account.revocation_endpoint.clone() else {
            return Err(error::endpoint_missing("endpoints.revocation"));
        };

        let token = account.resolve_token()?;
        let (revoked, secret, hint) = revoked_token(&token);
        let secret = secret.to_owned();

        let mut app = App::with_terminal(&account.net);

        let mut session = account.oauth_session(endpoint.clone());
        session.client_secret = account.client_secret(&mut app)?;

        let mut params = Oauth20TokenRevokeParams::new(&account.client_id, secret);
        params.token_type_hint = Some(hint);

        match app.oauth20_token_revoke(&mut session, &endpoint, params)? {
            Ok(()) => printer.out(TokenRevokeOutput { revoked }),
            Err(res) => Err(error::oauth_error(
                "Revoke token error",
                &res.error,
                res.error_description,
                res.error_uri,
                None,
            )),
        }
    }
}

/// Which of the stored `token` is revoked, its secret and the hint sent
/// with it: the refresh token when one is stored, as RFC 7009 section
/// 2.1 recommends, its revocation also invalidating the access tokens of
/// its grant, else the access token.
fn revoked_token(
    token: &Oauth20AccessTokenSuccessParams,
) -> (TokenKind, &str, Oauth20TokenTypeHint) {
    match &token.refresh_token {
        Some(refresh) => (
            TokenKind::RefreshToken,
            refresh.expose_secret(),
            Oauth20TokenTypeHint::RefreshToken,
        ),
        None => (
            TokenKind::AccessToken,
            token.access_token.expose_secret(),
            Oauth20TokenTypeHint::AccessToken,
        ),
    }
}

/// The receipt of a revocation: which stored token went.
#[derive(Clone, Copy, Debug, Eq, PartialEq, JsonSchema, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenRevokeOutput {
    /// The kind of the revoked token.
    pub revoked: TokenKind,
}

/// The kind of a stored token.
#[derive(Clone, Copy, Debug, Eq, PartialEq, JsonSchema, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TokenKind {
    /// The access token, revoked when no refresh token is stored.
    AccessToken,
    /// The refresh token, revoking its grant.
    RefreshToken,
}

impl fmt::Display for TokenRevokeOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.revoked {
            TokenKind::AccessToken => writeln!(f, "Access token successfully revoked"),
            TokenKind::RefreshToken => writeln!(f, "Refresh token successfully revoked"),
        }
    }
}

#[cfg(test)]
mod tests {
    use io_oauth::{
        rfc6749::issue_access_token::Oauth20AccessTokenSuccessParams,
        rfc7009::revoke::Oauth20TokenTypeHint,
    };
    use serde_json::{from_str, json, to_value};

    use crate::token::revoke::{TokenKind, TokenRevokeOutput, revoked_token};

    fn token(json: &str) -> Oauth20AccessTokenSuccessParams {
        from_str(json).unwrap()
    }

    /// A stored refresh token is the one revoked, hinted as such, and
    /// the receipt names it.
    #[test]
    fn the_refresh_token_is_revoked_when_one_is_stored() {
        let stored = token(r#"{"access_token":"at","token_type":"Bearer","refresh_token":"rt"}"#);
        let (revoked, secret, hint) = revoked_token(&stored);

        assert_eq!(revoked, TokenKind::RefreshToken);
        assert_eq!(secret, "rt");
        assert!(matches!(hint, Oauth20TokenTypeHint::RefreshToken));

        let receipt = to_value(TokenRevokeOutput { revoked }).unwrap();
        assert_eq!(receipt, json!({ "revoked": "refresh-token" }));
    }

    /// Without a refresh token, the access token is revoked.
    #[test]
    fn without_a_refresh_token_the_access_token_is_revoked() {
        let stored = token(r#"{"access_token":"at","token_type":"Bearer"}"#);
        let (revoked, secret, hint) = revoked_token(&stored);

        assert_eq!(revoked, TokenKind::AccessToken);
        assert_eq!(secret, "at");
        assert!(matches!(hint, Oauth20TokenTypeHint::AccessToken));

        let receipt = to_value(TokenRevokeOutput { revoked }).unwrap();
        assert_eq!(receipt, json!({ "revoked": "access-token" }));
    }
}
