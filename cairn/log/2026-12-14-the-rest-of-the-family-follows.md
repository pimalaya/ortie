---
cairn: log
change: the-rest-of-the-family-follows
landed: 2026-12-14
---

# On the split core

Ortie's part of io-free's change the-rest-of-the-family-follows (io-free cairn/changes/the-rest-of-the-family-follows), after Himalaya's on the-core-knows-no-request: io-free names no request any more, the requests live in one crate per domain (io-net, io-fs, io-env, io-process, io-time) and the hosts in one crate per domain and runtime (io-net-std, io-fs-std, io-env-std, io-process-std, io-time-std). io-free-hosts leaves the manifest. Nothing a user sees changes.

## What landed

- Cargo.toml: io-free-hosts out; io-net, io-fs and the five std hosts in. The `rustls-ring`, `rustls-aws`, `native-tls` and `vendored` features forward to io-net-std where they forwarded to io-free-hosts. Every family crate of the graph is pinned by git in `[patch.crates-io]`: io-free, the domains (io-env, io-fs, io-net, io-notify, io-process, io-time), the std hosts and io-socks on master, io-http, io-oauth and pimalaya-config on coroutine-v2.
- src/app.rs: the catalogue names `io_net_std`, `io_env_std`, `io_fs_std`, `io_process_std` and `io_time_std`.
- Imports: `io_free::net::*` became `io_net::*`, the probe of `account check` calling its requests through `io_net::NetAsk`; `io_free::fs::path::FsPath` became `io_fs::path::FsPath`; `io_free_hosts::net::view`, `proxy` and `tls` became `io_net_std::view`, `proxy` and `tls`; `fs_path_from_std` comes from io-fs-std.
- Docs naming io-free-hosts (src/main.rs, CONTRIBUTING.md, cairn/spec/config.md, the CHANGELOG's catalogue entry) name the new crates.

## Checks

- Tests against the reference tree (21634de, built on the pre-split sources of io-free 6888fc1, io-free-hosts 94a82b2, io-http 8cb932f, io-oauth 1579703, io-socks 2b07101 and pimalaya-config d8a1701): 45 unit and 112 integration tests passed, 8 live ignored, by default and with all features, the same names and outcomes on both sides. Clippy with `-D warnings` clean on every feature set of the CI matrix.
- Outputs against the reference binary (both built in debug with the default features): 188 offline runs, every `--help`, `-h` and `help` of the command tree, the missing, broken and refused configurations, usage errors, `account list`, `show` and `check`, the token commands, `auth get`, `resume` and `listen` against closed loopback ports, a REPL and an MCP session, and the completion, manual and JSON Schema generators, in text and `--json`. Every stdout, stderr and exit code is identical but for the build's git line in the manual pages (the reference was built from an archive) and the durations relative to the clock in `token inspect`, which two runs of the reference also differ in.
- Nothing ran against a real account, a provider or the user's configuration.
