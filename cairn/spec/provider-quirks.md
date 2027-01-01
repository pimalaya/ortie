---
cairn: spec
capability: provider-quirks
status: current
---

# Provider quirks

Per-provider OAuth 2.0 quirks learned while testing against the providers. The provider accounts of the README apply them; this is the reference for an account written by hand and for understanding why one might fail. The full field reference lives in config.sample.toml.

## Google

### Requirement: Current Google endpoints
Configs SHALL use `https://accounts.google.com/o/oauth2/v2/auth` and `https://oauth2.googleapis.com/token`; the legacy pair can be rejected at consent with "This app is blocked". Google publishes no `registration_endpoint`, and lets 100 users at most, over a project's whole life, sign in with an application it has not verified: the README's account takes a Desktop client of the user's own, created in Personal mode, which signs in the account that created it alone, with no verification, no cap, no unverified-app warning and no 7-day expiry. The APIs it reaches SHALL be enabled in its project. Its scopes are `https://mail.google.com/` (Gmail, IMAP and SMTP), the whole `calendar` (the Calendar API and CalDAV), `contacts` (the People API) and `tasks`; CardDAV takes `carddav`. Google refresh tokens require `extras.access_type = "offline"`, not an `offline_access` scope. CardDAV and the People API take two scopes that are not interchangeable, `auth/carddav` and `auth/contacts`. A client in a project of the External type has its refresh tokens expire after 7 days while its consent screen stays in testing.

## Microsoft

### Requirement: Outlook scope resource
IMAP/POP/SMTP scopes SHALL use the `https://outlook.office.com/` resource (`IMAP.AccessAsUser.All`, `POP.AccessAsUser.All`, `SMTP.Send`), never `outlook.office365.com` (a mail host, not a scope resource, rejected with `invalid_scope`). Microsoft publishes no `registration_endpoint`. Pimalaya's application is registered with `http://localhost`, any port, and refuses `127.0.0.1`. Graph needs a Graph-registered client, such as Pimalaya's, and Graph scopes, in an account of its own since Entra issues a token for one resource. The device grant uses `.../oauth2/v2.0/devicecode` with the matching `.../token`. An application of the user's own registers `http://localhost` under the "Mobile and desktop applications" platform, which an organisation refusing Pimalaya's application needs.

## Fastmail

### Requirement: Fastmail resource and redirect
The Fastmail authorize endpoint SHALL receive the JMAP session URL as RFC 8707 resource and a non-empty scope, or it bounces pre-consent; the session's RFC 9728 metadata names the resource. It forwards every authorization parameter to a strict check, so none beyond RFC 6749, PKCE, `resource` and `login_hint` is sent. Its dynamic registration answers the same client id to the same request, and since November 2026 accepts loopback redirects: the README's client `df6e41ae` was registered with `http://127.0.0.1/` and `http://localhost/`, and the listener catches `http://localhost/` on an ephemeral port. Its metadata also advertises client ID metadata documents (`client_id_metadata_document_supported`), unused so far.
