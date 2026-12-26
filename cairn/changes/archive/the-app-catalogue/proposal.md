---
cairn: change
id: the-app-catalogue
status: landed
created: 2026-12-09
---

# The app catalogue

## Why

io-free's change the-app-catalogue (io-free cairn/changes/the-app-catalogue, owner rulings of 2026-12-09, phase 6) rewrites every application once onto io-free's app catalogue: an application declares its io-free modules with `app!`, builds an `App` from its configuration, and runs the libraries' commands on it, instead of each library shipping a std client that builds its own host.

Ortie drove io-oauth 0.8.0's `Oauth20ClientStd`, which opened one pimalaya-stream TCP or TLS stream per exchange, read the configuration through pimalaya-config 0.6's std loader, resolved the client secret with the std `Secret::get`, and kept a TLS table of its own that folded the ALPN list into pimalaya-stream's `Tls`. io-oauth (8b3e4f7) replaced its client with `Oauth20Run` and `Oauth20Session`, and pimalaya-config (12d684f) became I/O-free: its loader, its secret commands and its `net::TlsConfig` run on io-free requests. pimalaya-stream is retired.

## What

- src/app.rs: one `app!` declaring io-free-hosts' `net::std`, `env::std`, `fs::std`, `process::std` and `time::std`, and `App::with_terminal`, which lends the terminal to a secret command as `Secret::get` did.
- The account projects its `tls` table once, through pimalaya-config's `net::profile_view` with no proxy table (the environment's proxy, as before), onto the one profile of an io-free-hosts `NetView` whose reads wait at most 60 seconds, pimalaya-stream's default. The `Account` holds it in an `Arc`, each command building its `App` from it.
- Every exchange runs as an `Oauth20Run` command on an `Oauth20Session` from `Account::oauth_session`, which carries the account's ALPN list; the client secret is resolved on the same `App` (`Secret::resolve`) when the command needs it, as before.
- `account check` probes an endpoint with io-free's `NetConnect`, `NetWrite` and `NetRead` on the `App`, the HEAD request and the status line unchanged.
- The configuration loads through `pimalaya_config::toml::load` on an `App` built from the default view (`Config::load`), a missing one still failing with `ConfigMissingError` itself.
- The storage commands keep their std process, built from `CommandConfig::argv`.
- Ortie's TLS table types (`TlsConfig`, `TlsClientConfig`, `TlsProviderConfig`, `RustlsConfig`, `RustlsCryptoConfig`, `TlsConfig::into_tls`) give way to pimalaya-config's; `account show` keeps its JSON values through output enums of its own.
- Manifest: pimalaya-stream gone; io-free, io-free-hosts and io-http added; the TLS features forward to io-free-hosts; git pins in `[patch.crates-io]`.

## User-visible differences

Forced by the libraries, said in the CHANGELOG:

- A device wait goes on polling after a network failure (io-oauth's `oauth20_device_access_token_await`, RFC 8628 section 3.5).
- ALPN defaults to io-http's `http/1.1` when the account names none, where none was offered: it is also what lets io-free-hosts read `https_proxy` for the endpoint.
- native-tls offers the `alpn` identifiers too.
- The `Host` header leaves out the default port.
