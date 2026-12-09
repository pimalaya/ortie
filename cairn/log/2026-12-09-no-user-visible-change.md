---
cairn: log
change: no-user-visible-change
landed: 2026-12-09
---

# No user-visible change

The owner ruled the app catalogue internal machinery (io-free cairn/changes/the-app-catalogue, journal "Owner rulings after the run"): the differences 2026-12-09-the-app-catalogue listed are taken back where Ortie can, on io-free 84df986, io-free-hosts fe5300a and pimalaya-config 1db01d3.

- `alpn` has its old meaning again: an absent or empty list sends no ALPN extension (`Account::oauth_session` hands the list to io-http's layer as is, the `account check` probes following). The `http/1.1` default only served to make `https_proxy` apply, and io-free-hosts reads the environment's proxy the old way for every connection again. tests/token_refresh.rs `an_account_without_alpn_offers_none` reads the ClientHello's ALPN extension (none for no list and for an empty one, the list alone otherwise); src/config.rs checks the session offers nothing by default.
- Kept: native-tls offers the configured `alpn` identifiers, where it ignored them (additive, as for sirup); the device wait polls through network errors (io-oauth audit 2026-12-06).
- Not restored: the `Host` header of the OAuth exchanges leaves out the default port, where io-oauth 0.8.0 sent `host:port` always. io-http writes a `Host` only when the request has none, but io-oauth's `Oauth20Session::post` builds every exchange's request with no way for the application to add a header.
- Core follow-ups: src/app.rs `AppConfig(Arc<NetView>)`, so `App::with_terminal` builds an `App<'static>` from the account's shared view; `Config::load` hands pimalaya-config the paths through `fs_path_from_std`, so a `-c` path that is not UTF-8 is read exactly.

Tests: 45 unit and 112 integration before, 45 and 112 after (the ALPN test replaced), 8 live ignored.

Capabilities moved: config ("ALPN is a config key", the proxy rule of "The TLS table projects onto the net profile").
