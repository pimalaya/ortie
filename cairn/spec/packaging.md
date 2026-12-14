---
cairn: spec
capability: packaging
status: current
---

# Packaging

Ortie is a thin, config-driven front-end over io-oauth, the OAuth engine. It ships as a binary only, with no library surface, and adopts OAuth 2.1-compatible defaults without modelling a protocol version.

### Requirement: Pure CLI binary
Ortie SHALL build as a binary with no public library API. The lib target and the `cli`/`client` cargo features do not exist; the CHANGELOG redirects the rare library user to io-oauth.

### Requirement: TLS-only feature set
The cargo features SHALL be the TLS providers (`rustls-ring`, `rustls-aws`, `native-tls`) and `vendored`, and no other, the default set being `rustls-ring` and `vendored`, as in the other Pimalaya CLIs.

### Requirement: No version switch
Ortie SHALL NOT expose a `version` config option for OAuth 2.0 versus 2.1. 2.1 is a constraint profile of 2.0 with identical wire messages; Ortie adopts 2.1-compatible defaults (S256 PKCE, exact redirect matching, refresh rotation) with explicit 2.0 escape hatches (`pkce = false`, `pkce = "plain"`). A hard-strict mode, if ever needed, would land later as a single `strict = true` flag.

### Requirement: Licence
Ortie SHALL be dual-licensed MIT OR Apache-2.0.

### Requirement: Hosts are ASCII
Ortie SHALL build url's IDNA without a Unicode back end, `idna_adapter` being pinned to 1.0.0 in Cargo.toml. A host SHALL be written in ASCII, an internationalised one in its Punycode form (`xn--…`), and a URL with a non-ASCII host SHALL be refused when parsed.

#### Scenario: An internationalised token endpoint
- **GIVEN** `endpoints.token = "https://bücher.example/token"`
- **WHEN** the configuration is read
- **THEN** it is refused, and the same account is read with `endpoints.token = "https://xn--bcher-kva.example/token"`

### Requirement: Dependencies name their features
Every dependency SHALL be declared with `default-features = false` and the features Ortie uses, so a default turned on upstream never reaches the binary. clap SHALL be built without `color` and `wrap_help`, and pimalaya-cli without env_logger's `auto-color`: help, usage and logs carry no colour, nothing asks the terminal for its size, and help prints each paragraph on one line.

### Requirement: Dependency checks pass clean
`cargo deny check` SHALL pass over the targets deny.toml lists, which are the release targets and the ones people build from source. A duplicate the tree cannot avoid stays a visible warning rather than a skip: today getrandom 0.2, which ring 0.17 needs until its next release.

### Requirement: Live provider suites
The binary SHALL carry one ignored integration suite per provider under tests/ (google.rs, microsoft.rs, fastmail.rs), run with `--ignored`, each holding the helpers it uses as every test file does. Each SHALL hold an `anonymous` module that runs on public or made-up clients and touches no account, its accounts taken from the provider accounts of the README (the suite's `readme_account`) where one fits so a provider drifting from the README fails it, and MAY hold a `credentialed` module reading `ORTIE_`-prefixed variables, which CI runs in the upstream repository only. CI SHALL run the suites weekly (Mondays 02:00 UTC, the family's slot for ortie) and by hand (`gh workflow run tests.yml`), never on a push, and a release SHALL run them by hand on the commit it tags; the offline jobs run on every push. A client secret SHALL reach the binary through a secret command and a key or certificate through a file only its owner reads, never argv nor the configuration, and no assertion SHALL print a token or secret. CI SHALL run each suite in its own job at `RUST_LOG=debug` at most.

### Requirement: Two test levels
Unit tests SHALL live in the closing `mod tests` of the file whose items they test and need no network: a decision Ortie takes (the endpoint probe, the device poll pacing, the revoked token, a refresh rotated elsewhere, an error's code) SHALL be a function those tests call with its inputs. Integration tests SHALL live under tests/ and run the built binary on local files, the OS and the provider suites. A test file SHALL hold every helper it uses: no module is shared between test files.

### Requirement: The command tree follows the family
The top-level commands SHALL be `auth`, `token`, `repl`, `mcp` and `account`, then the standard commands in the family's order, `completion`, `manual`, `json-schema`, with pimalaya-cli's abouts. The help of `repl` SHALL open with "Start a session running commands over one account" and name "`quit`, `exit`, or EOF" as its end.

#### Scenario: The help
- GIVEN any configuration
- WHEN `ortie --help` runs
- THEN its commands read `auth`, `token`, `repl`, `mcp`, `account`, `completion`, `manual`, `json-schema`, `help`

### Requirement: The Nix package installs what the binary generates
package.nix SHALL generate the manual pages, the shell completions and the JSON Schemas through the standard commands under their official names (`manual`, `completion`, `json-schema`), never a hidden alias, into share/man, share/completions and share/schemas, beside share/doc/ortie/config.sample.toml. Its `meta.changelog` SHALL link the GitHub release of the tag it builds (`releases/tag/<tag>`).
