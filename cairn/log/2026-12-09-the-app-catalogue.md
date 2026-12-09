---
cairn: log
change: the-app-catalogue
landed: 2026-12-09
---

# The app catalogue

Phase 6 of io-free's change the-app-catalogue (io-free cairn/changes/the-app-catalogue) for Ortie: every network exchange, the configuration loading and the secret commands run on one io-free catalogue over io-free-hosts, on io-oauth 8b3e4f7 (`Oauth20Run`, `Oauth20Session`) and pimalaya-config 12d684f (I/O-free). pimalaya-stream is gone.

## What landed

- src/app.rs: `app!` with io-free-hosts' `net::std`, `env::std`, `fs::std`, `process::std`, `time::std`; `App::with_terminal` lends the terminal to a secret command; `NET_READ_TIMEOUT`, 60 s, pimalaya-stream's default.
- src/account.rs: `Account::new` projects the `tls` table (pimalaya-config's `net::TlsConfig`) through `net::profile_view`, no proxy table, onto a one-profile `NetView` held in an `Arc`; `oauth_session` carries the account's ALPN list on io-http's layer, the layer's default `http/1.1` when it names none, and the `account check` probes offer the same (tests/token_refresh.rs `an_account_without_alpn_offers_http_1_1` reads it from the ClientHello); `client_secret` runs `Secret::resolve` on the `App`. The storage commands run from `CommandConfig::argv`.
- Grants, resume, refresh, revoke, the device wait and the MCP device poll call `Oauth20Run` commands; the refresh keeps naming a connection failure `Refresh access token error` alone. The redirect listener is io-oauth's `client::redirect`.
- src/account/check.rs: the probe connects, writes its HEAD request and reads the status line through io-free's net requests on the `App`.
- src/config.rs: `Config::load` runs `pimalaya_config::toml::load` on an `App` over the default view, a missing configuration still failing with `ConfigMissingError` itself; the paths take `shell::expanded_opt`; Ortie's TLS types are gone. src/account/show.rs keeps its JSON through `AccountShowTlsProvider` and `AccountShowRustlsCrypto`.
- Manifest: pimalaya-stream dropped; io-free, io-free-hosts (`std`, `env`, `fs`, `net`, `process`, `time`) and io-http added; the TLS features and `vendored` forward to io-free-hosts; io-free, io-free-hosts and io-socks pinned on master, io-http and io-oauth on coroutine-v2, pimalaya-config on coroutine-v2.
- tests/repl.rs: the failing line of `piped_json_session_prints_errors_on_stdout` is `auth get` (device authorization at a closed port, failing at once) where `auth resume dc-test` now waits out the device code; the TLS tests of src/config.rs check the net profile and the session instead of the folded handle.

## User-visible differences

The device wait polls on after a network failure; ALPN defaults to `http/1.1`, which keeps `https_proxy` applying; native-tls offers the `alpn` identifiers; the `Host` header leaves out the default port. Each is in the CHANGELOG.

Tests: 45 unit and 111 integration before, 45 and 112 after, 8 live ignored.

Capabilities moved: config ("The TLS table projects onto the net profile" replaces "One TLS conversion, taking the ALPN list"; "ALPN is a config key"), auth ("Device grant runs").
