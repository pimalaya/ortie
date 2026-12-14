# Contributing guide

Thank you for investing your time in contributing to Ortie.

Whether you are a human or an AI agent, read these in order before touching the code:

1. the [Pimalaya README](https://github.com/pimalaya) for what the project is and how its repositories stack;
2. the [Pimalaya CONTRIBUTING](https://github.com/pimalaya/.github/blob/master/CONTRIBUTING.md) guide, which chains to the shared architecture and guidelines;
3. the inline header documentation, starting with src/main.rs: it is the architecture document of this crate;
4. the cairn/ folder, which follows [Cairn](https://github.com/pimalaya/cairn): spec/ is current truth, changes/ holds in-flight proposals (landed ones move to changes/archive/), and log/ is the dated history; `sh cairn/verify.sh` checks the structure.

Everything below documents only what differs from the Pimalaya standards.

## Where changes belong

Ortie is a pure CLI binary: the glue between a user's TOML configuration and the OAuth engine it drives. Fixes usually land in one of two places, so triage before patching:

- OAuth wire semantics (grants, PKCE, token requests) belong in [io-oauth](https://github.com/pimalaya/io-oauth);
- configuration shape, samples, token storage and command UX live here.

The shared clap, printer, first-run welcome, REPL loop and MCP protocol come from [pimalaya/cli](https://github.com/pimalaya/cli), the TOML loader, account resolution and secret resolution from [pimalaya/config](https://github.com/pimalaya/config), and the network, environment, file, process and clock modules of the io-free catalogue (src/app.rs) from the std host crate of each domain ([pimalaya/io-net-std](https://github.com/pimalaya/io-net-std) and its siblings io-env-std, io-fs-std, io-process-std and io-time-std).

## Feature matrix

The binary always ships the full CLI; the only cargo features left are the TLS providers (rustls-ring default, rustls-aws, native-tls) and vendored (default). Build against a non-default provider to check it still compiles:

```sh
cargo build --no-default-features --features native-tls
```

## Live provider suites

The ignored suites tests/google.rs, tests/microsoft.rs and tests/fastmail.rs run the binary against the real providers: `cargo test --test google -- --ignored anonymous::` uses public or made-up clients and touches no account, `credentialed::` mints Microsoft client-credentials tokens on the test tenant and needs its secrets. CI runs them weekly, Mondays at 02:00 UTC, and by hand with `gh workflow run tests.yml`, never on a push: a push storm would hit the providers' throttling. A release runs them by hand on the commit it tags.
