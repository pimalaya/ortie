---
cairn: tasks
change: the-app-catalogue
---

# Tasks

- [x] src/app.rs: the catalogue (`net`, `env`, `fs`, `process`, `time` from io-free-hosts) and `App::with_terminal`
- [x] Account: the `tls` table projected onto a `NetView` (`profile_view`, environment proxy, 60 s reads), `oauth_session` carrying the ALPN list (io-http's `http/1.1` when the account names none), `client_secret` resolved on the `App`
- [x] Grants, resume, refresh, revoke and the MCP device poll on `Oauth20Run`; the redirect listener renamed (`oauth20_redirect_await`, `oauth20_redirect_await_on`)
- [x] `account check` probes on io-free's net requests
- [x] `Config::load` on `pimalaya_config::toml::load`; `shell::expanded_opt` for the paths; tests off `from_paths`
- [x] Storage commands from `CommandConfig::argv`
- [x] Ortie's TLS types removed for pimalaya-config's `net::TlsConfig`; `account show` output enums of its own
- [x] Manifest: pimalaya-stream dropped, git pins, TLS features on io-free-hosts
- [x] The REPL test whose failing line became a device wait now fails on `auth get`, at once
- [x] CHANGELOG, CONTRIBUTING, sample comment, src/main.rs header
- [x] Fold into config and auth specs, log
