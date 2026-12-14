---
cairn: log
change: the-tables-need-no-network
landed: 2026-12-14
---

# The tables need no network

pimalaya-config split its `net` feature (pimalaya-config cairn/log/2026-12-14-the-tables-need-no-network.md): `net` models the `tls` and `proxy` tables with no network crate, so a binary built with no network backend reads them, and `net-std` adds their projection onto io-net-std's view, `profile_view` moving to `net::view`. Ortie always reaches the network, so it takes the projection as before. Nothing a user sees changes.

## What landed

- Cargo.toml: pimalaya-config takes `net-std` beside `toml` where it took `net`. The lock records pimalaya-config by path while the config change is local (an untracked .cargo/config.toml).
- src/account.rs: `profile_view` comes from `pimalaya_config::net::view`.

## Checks

- Tests, before (the pushed tree, `--locked`) and after: 157 passed and 8 ignored by default and with all features, per binary the same.
- Clippy with `-D warnings` and `--all-targets` clean on the five sets of the `features` job. `cargo fmt --check`, `cargo deny check` and cairn/verify.sh clean. Rustdoc with `-D warnings` fails on the bare URL of a doc comment in src/auth/get.rs, as on the pushed tree, untouched here.
- Nothing ran against a real account or the user's configuration.

Capabilities moved: none.
