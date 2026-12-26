//! # Ortie
//!
//! A CLI managing OAuth 2.0 tokens from a TOML configuration, and the
//! architecture document of the repository: how the binary is layered
//! and where each concern lives. The roadmap lives in cairn/changes/,
//! the current truth in cairn/spec/, the landed history in cairn/log/.
//!
//! ## Layering
//!
//! Ortie is a thin, config-driven front-end over [io-oauth], the OAuth
//! engine: I/O-free coroutines organised per RFC, run through its
//! `Oauth20Run` commands on the catalogue [`app`] declares, the std host
//! of each io-free domain ([io-net-std], io-env-std, io-fs-std,
//! io-process-std, io-time-std: network, environment, files, programs,
//! clock). This repository is only the glue around it.
//!
//! What every Pimalaya CLI shares comes from [pimalaya-cli] (the flags,
//! the printer, the welcome, the REPL loop, the MCP protocol) and
//! [pimalaya-config] (the TOML loading and the account resolution), so
//! Ortie keeps its commands, its sentences and its flow state only.
//!
//! Parsing starts in [`cli`], the root clap parser. Bare `ortie` shows
//! the help, or the welcome when no configuration exists; otherwise it
//! routes into [`auth`], which obtains tokens by running the account's
//! grant, [`token`], which works on the stored one, and [`account`],
//! which lists the accounts, shows one and checks one.
//!
//! [`repl`] runs the whole command tree over one account held open, so
//! the secret store is unlocked once instead of per command, on the
//! shared REPL loop.
//!
//! [`mcp`] serves the grant and token trees to an agent as Model Context
//! Protocol tools, the
//! flows running in the server so no secret reaches the agent: the
//! shared crate answers the protocol, Ortie its tools and their flows.
//!
//! The config is user-owned: Ortie never writes it, and an account
//! starts from config.sample.toml, every field commented with a note,
//! or from a provider's ready-made account in the README, its client
//! and endpoints included. A person running Ortie
//! without a config meets the welcome ([`cli::welcome`], the shared one
//! in Ortie's words), which copies it from the release or the package,
//! share/doc/ortie/ beside the binary, or downloads it.
//!
//! Configuration is two layers. [`config`] holds the pure TOML DTOs,
//! each type ending in `*Config` and mirroring the nested
//! `[accounts.<name>]` shape. [`account`] flattens the account `-a` or
//! `default = true` selects into the runtime view commands consume, the
//! loading and the selection being pimalaya-config's.
//!
//! ## Conventions
//!
//! Endpoints are optional at parse time: each command checks the ones
//! it needs and fails naming the missing field. `token show` therefore
//! works on an account holding only a client id and the storage
//! commands until its token expires, while `auth get` requires its
//! grant's endpoints.
//!
//! Ortie never persists tokens itself: reads and writes go through
//! user-configured shell commands (pass, secret-tool, ...). Secrets
//! travel as SecretString and are never logged.
//!
//! Everything the user asked for goes to stdout, data and errors alike
//! (JSON with `--json`), distinguished only by the exit code; stderr
//! carries the logs and the welcome. Doc comments on the command structs
//! double as the CLI help: the first paragraph is `-h`, the rest
//! completes `--help`.
//!
//! A failure a caller is expected to act on, an OAuth refusal or a
//! missing token or endpoint, carries a stable code of the [`error`]
//! vocabulary, printed beside the message under `--json`.
//!
//! Each command prints one `*Output` type, a confirmation included, and
//! [`json_schema`] maps its invocation to that type's JSON Schema, which
//! `ortie json-schema` writes out.
//!
//! Device authorization (RFC 8628) is `grant = "device"`. The headless
//! grants are `grant = "client-credentials"` (RFC 6749 section 4.4),
//! authenticated by the client secret, and `grant =
//! "client-credentials-jwt"` (RFC 7523 section 2.2).
//!
//! The latter signs a JWT assertion with `client-key` and carries the
//! `x5t` thumbprint of `client-cert`. Neither issues a refresh
//! token, so auto-refresh silently re-runs the grant instead of
//! exchanging one.
//!
//! [io-oauth]: https://docs.rs/io-oauth
//! [io-net-std]: https://github.com/pimalaya/io-net-std
//! [pimalaya-cli]: https://docs.rs/pimalaya-cli
//! [pimalaya-config]: https://docs.rs/pimalaya-config

mod account;
mod app;
mod auth;
mod cli;
mod config;
mod error;
mod json_schema;
mod mcp;
mod repl;
mod token;

use std::{path::Path, process};

use clap::CommandFactory;
use pimalaya_cli::{
    clap::{meet_bare_invocation, parse},
    error::{ErrorReport, with_code},
    log::Logger,
    printer::StdoutPrinter,
    welcome::{is_wanted, shipped_sample},
};
use pimalaya_config::toml::ConfigMissingError;
use simd_cpu::SimdCpu;

use crate::{
    cli::{Cli, Session},
    config::Config,
    error::ErrorCode,
};

fn main() {
    // NOTE: the base64 codecs below read the installed CPU token, the
    // portable baseline until one is installed.
    let _ = SimdCpu::install_detected();

    let cli = parse::<Cli>();

    let mut printer = StdoutPrinter::new(&cli.json);

    let config_paths = cli.config.paths.as_ref();
    let account_name = cli.account.name.as_deref();

    let mut session = Session {
        config_paths,
        account_name,
        account: None,
        interrupt_handoff: true,
    };

    let result = Logger::try_init(&cli.log).and_then(|()| match cli.cmd {
        Some(cmd) => cmd.execute(&mut printer, &mut session),
        None => meet_bare_invocation(&printer, Cli::command(), || {
            let missing = Config::load(config_paths).err();
            missing.filter(|err| err.is::<ConfigMissingError>())
        }),
    });

    // NOTE: a person missing a configuration meets the welcome, a script
    // or a JSON caller the error.
    if let Err(err) = &result
        && let Some(missing) = err.downcast_ref::<ConfigMissingError>()
        && is_wanted(&printer)
    {
        let sample = shipped_sample("ortie");
        let path = Path::new(&missing.path);
        let welcome = cli::welcome(path, config_paths, sample.as_deref());
        eprint!("{welcome}");
        process::exit(1);
    }

    ErrorReport::<ErrorCode>::eval_coded(
        &mut printer,
        result.map_err(|err| with_code(err, error::code)),
    )
}
