# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Changed `resources` to take the bare hostname of an IMAP or SMTP server (`imap.fastmail.com`), which Fastmail asks for, and to send every entry as written, where a URL gained a trailing slash. A mistyped one is refused by the server (`invalid_target`), no longer when the configuration loads.

- Changed every network exchange, the configuration loading and the secret commands to run on one io-free catalogue (src/app.rs) over the std host of each domain (io-net-std, io-env-std, io-fs-std, io-process-std, io-time-std), in place of pimalaya-stream and io-oauth's removed std client. Commands and configuration keys are unchanged; the `tls` table is now pimalaya-config's own, with the same keys.

- Changed a device wait (`auth get` on the device grant in a terminal, `auth resume <DEVICE_CODE>`) to go on polling after a network failure, the interval doubling up to one minute, until the device code expires (RFC 8628 section 3.5), where it failed at the first one. A refusal still ends it at once. This is io-oauth's device wait.

- Changed `alpn` to reach native-tls as well, which now offers the configured identifiers where it ignored them.

- Changed the requests' `Host` header to leave out the scheme's default port, as io-http writes it.

- Changed the errors of a network exchange to read as their chain, one level per message, the causes in `sources`.

- Changed the README's Google account to a client of your own, created in Google's Personal mode: Pimalaya's application leaves Ortie until the command-line tools can go through Google's verification, and stops working on 15 January 2027.

- Changed the minimum Rust version to 1.92 (from 1.89), the one io-net-std declares.

- Changed a connect and each write to wait one minute at most, where they waited as long as the system let them (over two minutes on Linux for a connect).

### Fixed

- Fixed `--log-file` following a symbolic link to an existing file: any link is refused, as its help says.

- Fixed the username and the password of a proxy URL being sent percent-encoded, so `al%40ice` now authenticates as `al@ice`, and `http://proxy:80` reaching port 8080 where it names port 80.

### Security

- Fixed a proxy variable of the environment naming an `https://` proxy being reached as a plain HTTP proxy, its `Proxy-Authorization` sent in clear: Ortie speaks no TLS to a proxy, so the exchange now fails (exit 1). A proxy speaking plain HTTP is named `http://`.

- Fixed a first proxy variable (`all_proxy` before `https_proxy`, lowercase before uppercase) that is no proxy URL, `socks4://` included, being skipped for the next one and finally for a direct connection: the exchange now fails naming the variable.

- Fixed proxy credentials that could never authenticate being sent anyway, a SOCKS5 username without a password sending an empty one: they are now refused before connecting.

## [3.1.0] - 2026-11-28

### Added

- Added the Google data disclosure of Pimalaya's Google application, which `auth get` shows before the sign-in on an account using its client id, asking `Agree and continue? [y/N]` in a terminal.

  It lists the Google data the account's scopes reach and how it is used, with the privacy policy's link, before anything is sent.

- Added `--agree-data-use` to `auth get`, agreeing to that disclosure beforehand.

  Without it, a run that cannot ask (`--json`, piped, a REPL line) fails coded `agreement-missing`, its message holding the disclosure.

- Added `--agree-data-use` to `ortie mcp`, without which `auth_get` on Pimalaya's Google application fails coded `agreement-missing`.

  The `auth_get` answer gains `disclosure`, the text to show the user with the link or the code, `null` on any other account.

- Added the `agreement-missing` failure code.

### Changed

- Changed the README's Google account to Pimalaya's Google application, its client id and secret filled in, with the `mail.google.com`, `calendar`, `contacts` and `tasks` scopes.

  The application is in production pending Google's verification: an unverified-app warning and a 100-user cap until then.

- Changed config.sample.toml to Himalaya's shape: one commented key per line, alternative values in brackets, `tls.client` as flat keys, the custom section folded into commented keys with notes; only `default`, `client-id` and the storage commands stay active.

### Fixed

- Fixed two unit tests binding a loopback socket, which failed in a build sandbox without network, such as the Nix one on macOS: the redirection port rule is now tested without I/O.

## [3.0.0] - 2026-11-21

Ortie 3 aligns on the other Pimalaya CLIs. The configuration wizard and the hooks are gone: provider accounts are pasted from the README, and the storage write command does what a hook did. Every `--json` output is camelCase, described by `json-schema`, and every failure carries a stable `code`. New commands revoke a token, catch a handed-off redirection, list, show and check accounts, and serve the token lifecycle to AI agents over MCP without ever handing out the token.

MIGRATION.md lists what to act on when upgrading from 2.x, and from 1.x.

### Added

- Added `token revoke`, revoking at the new `endpoints.revocation` the stored refresh token, or the access token when none is stored (RFC 7009).

  `--json` prints `{"revoked": "refresh-token"}` or `{"revoked": "access-token"}`. The storage is left as it is.

- Added `auth listen`, catching the redirection of a flow a non-interactive or `--json` `auth get` handed off, then completing it as `auth resume` does.

  The `auth get` handoff object gains `redirectUri`. With neither `--redirect-uri` nor `endpoints.redirection`, `auth listen` exits 2 coded `usage-invalid`, pointing at the redirect URI `auth get` printed; on an `endpoints.redirection` that is not an http URI on a loopback host it exits 1 coded `redirection-unsupported`.

- Added `--handoff <PATH>` to `auth listen` and `auth resume`, reading the object `auth get --json` prints from a file, or from stdin for `-`, in place of `--state` and `--pkce`, whose values other local users can read on the command line.

  `ortie --json auth get > flow.json` then `ortie auth listen --handoff flow.json` finishes a flow. It conflicts with both flags and serves the authorization code grant alone, refused coded `usage-invalid`, exit 2, on another; `--handoff -` is refused inside a session, coded `stdin-taken`.

- Added `ortie mcp`, a Model Context Protocol server over stdio running the grants of one account for an agent.

  Its tools answer receipts and metadata, never a token: the state, the PKCE verifier and the device code stay in the server, which stores the token once the user consents.

  Without a flag only `token_inspect` and `auth_status` are listed. `--allow-write` adds `auth_get`, `auth_resume` and `token_refresh`, and `--allow-revoke`, which needs it, adds `token_revoke`.

- Added `account list`, listing the accounts of the configuration with their grant, `{"accounts": [{"name", "default", "grant"}]}` under `--json`.
- Added `account show`, printing every property of one account as the configuration loads it, the `-c` layers merged and the defaults filled in, reaching nothing.

  The text is `Account: <name>` then one aligned field per property, labelled by its configuration key (`client-id`, `endpoints.token`, `storage.read.command`), a list one value per line; `--json` prints `{"account": {"name", ...}}`, `tls` left out when no TLS key is set. A raw secret is never printed: `client-secret.raw: <redacted>`, or `{"raw": null, "redacted": true}`.

- Added `account check`, checking that `storage.read.command` prints a token, that the token is usable, and that each endpoint the grant uses answers, one row each, exiting 3 when one fails.

  Each row prints as soon as it is checked, a `check-finished` event (`{"event", "account", "check", "ok", "code", "error", "tls"}` under `--json`, a sentence such as `Reaching the token endpoint… OK` on a terminal), then the report, a blank line apart; the text report counts the checks that passed and lists each failed one and why. `--json` ends with `{"account", "checks": [{"check", "ok", "code", "error", "tls"}]}`, the rows `storage`, `token`, then `endpoints.<key>`. The token row fails on an expired token with no way to renew it, coded `token-expired`. Each endpoint is sent a `HEAD` request carrying no credential, the redirection none; an `https` one's row carries `tls`, the TLS configured.

- Added the `tls.cert`, `tls.client.cert` and `tls.client.key` account fields: a PEM certificate to trust beside the platform store, and a PEM client certificate and its key presented to a server asking for one (mutual TLS).
- Added the `resources` account field, the RFC 8707 resource indicators sent on the authorization request and the code exchange.
- Added the handoff of an interrupted wait: SIGINT, SIGTERM or SIGHUP reaching an interactive `auth get` while it waits for the redirection prints the `auth resume` command, state and verifier included, then exits 130.

  A REPL session keeps its behaviour: the signal ends it with 130, no handoff printed.

- Added the `ortie-account-list`, `ortie-account-show`, `ortie-account-check` (and `ortie-account-check.events`), `ortie-auth-listen`, `ortie-auth-resume`, `ortie-token-refresh`, `ortie-token-revoke` and `ortie-error` schemas to `json-schema`, and those of `completion`, `manual` and `json-schema` itself.
- Added a stable `code` to the failure object `--json` prints, for the failures a caller acts on; any other failure prints `"code": null`.

  The codes are `permission-denied` (`access_denied`, `authorization_declined`, a bare 403), `rate-limited` (a bare 429), `grant-invalid` (`invalid_grant`), `client-invalid` (`invalid_client`), `client-unauthorized` (`unauthorized_client`) and `scope-invalid` (`invalid_scope`).

  Then `device-code-expired`, `state-mismatch`, `token-missing`, `token-expired`, `endpoint-missing`, `redirection-unsupported`, `account-missing` (no account of the name `-a` gave), `account-default-missing`, `account-default-several`, `stdin-taken` and `usage-invalid`.

  The `ortie-error` schema, the MCP failures and the `error` answers of `auth_status` carry the code too.

- Added config.sample.toml to the release archives and the Nix package, as share/doc/ortie/config.sample.toml, which install.sh copies under its prefix.

### Changed

- **BREAKING**: Changed `--json` keys to camelCase; the configuration keeps its kebab-case keys.
- **BREAKING**: Changed `token refresh`, `auth resume` and a token-issuing `auth get` to print the receipt `{account, expiresIn, withRefreshToken}` under `--json`, instead of a `{"message": …}` sentence; the text names the account too, `Access token of account example successfully refreshed (expires in 1h)`.
- **BREAKING**: Changed the `auth get` handoff objects to drop `interactive`, which only told whether stdout was a terminal; a handoff file carrying it is still read.
- **BREAKING**: Changed `token inspect --json` to print `issuedAt` as an RFC 3339 instant in UTC, and `expiresAt`, the instant the token expires, in place of `expires_in`, the lifetime granted at issue.

  `expiresAt` lies in the past once the token expired, and is `null` when the store holds no issue time, the text then reading `Expires: unknown` where it read `in <lifetime>`.

- **BREAKING**: Changed the durations of the text output (`token inspect`, the issued-token receipt, the `auth get` device request) to a friendly form balanced up to days of 24 hours: `2d 4h` where `2days 4h` was printed, `400d` where `1year 1month 4days 7h 26m 24s` was. The JSON is unchanged.
- **BREAKING**: Changed a command line the grammar refuses under `--json` to print on stdout the failure object coded `usage-invalid`, instead of clap's text on stderr; it still exits 2.

  Without `--json`, clap's rendering stays on stderr. A bare `ortie --json` is refused the same way, "A command is required, see --help", where it printed the help.

- **BREAKING**: Changed the refusals Ortie makes after parsing the command line to exit 2 coded `usage-invalid`, as clap's own refusals do, instead of exit 1 with no code.

  This covers `auth listen` on a device or client credentials account or on a `--redirect-uri` that is not an http URI on a loopback host (the same fault in `endpoints.redirection` exits 1 coded `redirection-unsupported`) or given no redirection at all, `auth resume` on a client credentials account, `--state`, `--pkce` or `--redirect-uri` on a device account, an empty device code, and a redirected URI that does not parse.

- **BREAKING**: Changed `ortie repl` to print its errors on stdout, interactive or piped, as `ortie-error` objects under `--json`.

  On a terminal, a line that does not parse keeps clap's message on stderr. In a `--json` session the help goes to stderr, so stdout carries one JSON value per line, and a refused line is coded `usage-invalid`.

- **BREAKING**: Changed `ortie repl` to split its lines as a shell does, quotes, escapes and `#` comments included, and to take any command of the binary, where it took the `token` and `auth` trees alone.

  It infers subcommand prefixes as the command line does and takes `--json` on a line, for that line only. A line setting `-a`, `-c` or a log flag is refused naming it, and a `repl` or `mcp` line is refused coded `usage-invalid`.

- **BREAKING**: Changed `auth get` to print the authorization link, or the verification URI and user code, without opening a browser.
- **BREAKING**: Changed `auto-refresh` to default to true: `token show` refreshes an expired token unless the account sets `auto-refresh = false`.
- **BREAKING**: Changed `-c` to take one path per occurrence, repeated to merge several files (`-c public.toml -c private.toml`).

  A `:` is no longer read as a delimiter, which cut Windows paths such as `C:\Users\me\config.toml` at the drive letter.

- **BREAKING**: Changed the configuration loading to read every existing default path as a layer, each deep-merged on top of the ones before, so $HOME/.ortierc overrides $HOME/.config/ortie/config.toml where only the first file found was read.
- **BREAKING**: Changed `-a default` to take the account named `default`, where it took the account marked `default = true`; omit `-a` to take that one.
- **BREAKING**: Changed `tls` to the table every Pimalaya CLI reads, `tls.provider` (`rustls`, `native-tls`) and `tls.rustls.crypto` (`ring`, `aws`); the string `tls = "rustls-ring"` is refused as a value of the wrong type.
- **BREAKING**: Changed every configured URL to take an ASCII host only, an internationalised one written in Punycode (`https://xn--bcher-kva.example` for `bücher.example`).
- Changed the `client-certificate` account field to `client-cert`, matching `tls.cert` and `tls.client.cert`; `client-certificate` is still read.
- Changed `token show` to end the token with a newline, like every text output; `$(ortie token show)` and Pimalaya's secret commands strip it.
- Changed the text output of `token inspect` and `auth get` to aligned `Label: value` fields, one scope per line, and the links and commands to copy to a two-space indent.
- Changed piped `--json` output to print one value per line.
- Changed every `json-schema` schema to carry an `$id` naming the contract version, and to require the keys a command always prints.
- Changed the help, usage and logs to carry no colour, and the help to print each paragraph on one line, for the terminal to fold.
- Changed the help of a REPL command to name the binary (`Usage: ortie token show [OPTIONS]`), and a text error in a session to hint at restarting it with `--log-level`.
- Changed `token get` and `auth continue` to hidden aliases of `token show` and `auth resume`.
- Changed the order of the standard commands to `completion`, `manual`, `json-schema`.
- Changed the default cargo features to `rustls-ring` and `vendored`, a build with `native-tls` linking a vendored OpenSSL unless it passes `--no-default-features`.
- Changed config.sample.toml to one flat `[accounts.example]` table holding every field and its values, the defaults active.

  It ends with a commented custom section for an application of your own. The Google, Microsoft and Fastmail accounts moved to the README, one block to paste per account: `google`, whose client is left blank, `microsoft-graph`, `microsoft-imap-smtp` and `fastmail`, on Pimalaya's applications.

- Changed the wait for the redirection to end only on the redirect of its flow.

  A request to the loopback port that does not echo the state, goes to another path, is not a `GET` or carries neither a code nor an error is answered `404 Not Found`, and the wait goes on. The page answered to the redirect no longer claims a success.

- Changed `--pkce` to refuse a verifier that is not 43 to 128 unreserved characters (RFC 7636 section 4.1), without echoing it, and `--state` an empty state.
- Changed a token, device authorization or revocation endpoint answering an error status without an OAuth error body to fail naming the HTTP status.
- Changed an OAuth refusal to name its code as the server spelled it, `(code invalid_grant)` instead of `(code InvalidGrant)`; a code Ortie does not know reads `(unregistered code)`.
- Changed a token response to take `expires_in` as a numeric string too, and a missing `token_type` as `Bearer`.
- Changed the client secret sent as HTTP Basic credentials to be form-encoded first (RFC 6749 section 2.3.1); a secret made of letters, digits and `*-._~` is unchanged on the wire.

### Fixed

- **BREAKING**: Fixed several accounts marked `default = true` taking one at random: they are refused, naming them, with both ways of picking one.
- Fixed a failing storage command reporting its stdout, where the token is: `token inspect`, `account check` and the MCP tool `token_inspect` printed the token a failing read command wrote, and a write command echoing its input did the same.

  Both are reported by their stderr, or their program and exit status, the read command with a hint to run it yourself.

- Fixed a refresh refused `invalid_grant` because another process of the same account refreshed first, on a server rotating refresh tokens: Ortie reads the storage once more and takes the token stored meanwhile. A REPL or MCP session recovers the same way.
- Fixed a failed storage write after a refresh leaving the session on the old refresh token, which a rotating server had already invalidated.
- Fixed a refresh `token show` makes on its own failing with a bare connection error: it reads "Refresh access token error", the connection error as its cause.
- Fixed an `https` loopback redirection counted as captured, though the listener speaks plain HTTP: `auth get` and `auth listen` waited for ever and MCP `auth_get` answered `redirectCaptured: true`. It is finished through `auth resume`, `auth listen` refusing it.
- Fixed a configured `http` loopback redirection naming no port, such as `http://localhost`, binding port 80: it binds an ephemeral port, so `auth get` and the MCP server catch the redirection.
- Fixed an interactive `auth get` freeing the ephemeral redirect port between building the request and waiting for the redirect, and printing the state and the PKCE verifier of a flow it finishes itself.
- Fixed the `auth resume` command printed by `auth get` dropping a generated redirect URI, and its `-a` and `-c` ([#16](https://github.com/pimalaya/ortie/issues/16)).

  The code was exchanged without the `redirect_uri` its authorization request carried (RFC 6749 section 4.1.3), or against the default account.

- Fixed the commands `auth get` prints on Windows, double quoted for cmd and PowerShell instead of single quoted.
- Fixed the device `auth resume` command `auth get` prints not running on a device code starting with `-`: it puts `--` before the code.
- Fixed MCP `auth_resume` dropping the pending flow on a URI that does not parse or does not echo its state: the flow stays pending for the right URI, the refusal coded `state-mismatch` for a state and `usage-invalid` for a URI that does not parse.
- Fixed the device grant panicking, waiting without end or polling without pause on a lifetime or an interval the server chose.

  The lifetime is capped at one hour and the interval kept between 1 and 60 seconds, the bounded values being the ones the `auth get` device handoff reports as `expiresIn` and `interval`.

- Fixed an OAuth 2.0 endpoint able to make Ortie buffer an endless response, spin on a connection closed mid-body, or panic: response heads are capped at 64 KiB and bodies at 256 MiB.
- Fixed the state and the PKCE code verifier never repeating a character, which lowered their entropy.
- Fixed a token storage holding nothing failing with a JSON parse error: it fails coded `token-missing`, telling to run `auth get`.
- Fixed a credential command prompting for a password (`client-secret.command` behind a pinentry or `systemd-ask-password`) hanging the run: it reads the terminal when Ortie runs in one.
- Fixed a secret command that fails printing its output: it is named, with a hint to run it yourself, and a refused secret no longer echoes its value.
- Fixed the text error report writing the control characters of its causes raw to the terminal: each line is sanitized, the suggestions naming `--json` when a character was replaced.
- Fixed the text output printing the token type, the scopes, the user code and the verification URIs as the server wrote them, control and bidi characters included.
- Fixed a TOML parse error of the configuration printing its source line.
- Fixed `--log-file` creating the file under the umask and following a symbolic link: it is created at 0600 and a link is refused.
- Fixed a `--log-file` Ortie cannot open panicking with exit 101: the failure object is printed and the exit status is 1.
- Fixed the manual pages printing `vv<version>`.
- Fixed `token inspect` output missing its final newline.
- Fixed the REPL help describing its commands with internal notes.
- Fixed install.sh saving an HTTP error page as the archive and letting `tar` fail on it: it stops on the error.
- Fixed the Nix package calling the hidden `manuals` and `completions` aliases, shipping no JSON Schemas and linking a changelog page that does not exist.

### Removed

- **BREAKING**: Removed the `configure` command and its `wizard` alias, with the offer to run it a missing configuration made.

  An account starts from config.sample.toml instead: without a configuration, a terminal gets a welcome with the commands creating one, copied from the shipped sample or downloaded, and a script or `--json` an error naming the path. The `ortie-configure` key leaves `json-schema`.

- **BREAKING**: Removed dynamic client registration (RFC 7591), which only the wizard ran; the README's Fastmail account carries a registered client instead.
- **BREAKING**: Removed the hooks (`hooks.on-issue` and `hooks.on-refresh`) and the `notify` cargo feature; a `hooks` table is refused as any unknown key.

  `storage.write.command` receives the token JSON on every issue and refresh, so a command chained after it does what a success hook did.

- **BREAKING**: Removed the `ORTIE_CONFIG` environment variable; pass `-c "$ORTIE_CONFIG"` instead.

## [2.3.0] - 2026-10-02

### Added

- Added the `json-schema` command (hidden alias `json-schemas`), printing the JSON Schema of a command's `--json` payload.

  Four commands emit data and carry a key, named after the invocation the way the man pages are: `ortie-configure`, `ortie-auth-get`, `ortie-token-show` and `ortie-token-inspect`. Given `--dir`, it writes one file per key instead of printing a single one. `token refresh` and `auth resume` print a confirmation rather than data, so they carry none.

- Added the `alpn` account option, listing the ALPN identifiers offered during the TLS handshake.

  Empty by default, which is what Ortie already offered: an OAuth 2.0 endpoint is plain HTTPS and registers no identifier. `["http/1.1"]` is the one meaningful override, for a TLS middlebox refusing a handshake without ALPN. Only rustls reads it.

- Added `tls = "auto"`, naming the provider the binary was built with, which is what an omitted `tls` already selected.

### Fixed

- Fixed the macOS Keychain write command generated by the wizard, which omitted the `-s` service `security add-generic-password` requires, so storing the token failed after a successful authorization. The entry now names both the service and the account, and the read command still finds it. See [#15](https://github.com/pimalaya/ortie/issues/15).

- Fixed `configure --json` running the wizard's prompts when stdin is not a terminal, where the first of them could only fail.

  The command refuses the way it already did without `--json`, naming the sample configuration to write by hand instead.

- Fixed `completion` writing files to the working directory instead of printing the script to the standard output, which broke every packaging helper capturing stdout.

  `manual` now shares its shape: a positional list selecting what to generate, printed to stdout, and an optional `--dir` deciding where it lands instead of the directory it used to take as a positional argument.

  `ortie manual ./man` becomes `ortie manual --dir ./man`, and both accept command names (`ortie`, `ortie-token`) to generate a single item.

### Changed

- Changed the wizard's save step to the shape the other Pimalaya wizards take: one prompt, then the account is written.

  A configuration already there is offered ``Append account `<name>` to <path>?``, a missing one `Save this account to <path>?`, where two prompts used to ask the same thing in two halves. Declining either prints the account on stdout to place by hand.

  The account no longer reaches stdout on its way to that prompt, a terminal seeing it only when the offer is declined. `--json` and a redirected stdout still print it and touch no file, so `ortie configure > config.toml` works as before.

  The confirmation names the account and where it landed, points at `-a <name>` when another account holds the default, and still names `ortie auth get` when the account has an application to authorize with.

- **BREAKING**: `token inspect --json` no longer serializes the access token nor the refresh token.

  The command is documented as printing metadata around the token rather than the token itself, and its text rendering always did, but its JSON payload was a passthrough of the stored token response and handed out both secrets in clear.

  It now emits `token_type`, `issued_at`, `expires_in`, `with_refresh_token` and `scope`, the boolean replacing the `refresh_token` string. The raw access token comes from `token show`.

- Renamed `completions` and `manuals` to `completion` and `manual`, the plural staying as a hidden alias (`mans` still works too).

- Bumped pimalaya-stream to 0.3, whose `Read` and `Write` retry a stream reporting it is not ready. **Behaviour change.**

  A blocking socket is not supposed to report `EAGAIN`, yet callers saw one surface mid-exchange and end it with a bare `Resource temporarily unavailable (os error 35)`, macOS especially and the more readily the longer the exchange ran.

  The transport now retries such a failure for a minute before giving up with a `TimedOut` naming the budget, and arms a socket read deadline at connect time so a server going silent on a healthy connection stops blocking the caller forever.

  Its `StreamStd` is renamed `stream::Stream` and its connects take a per-transport options struct, which is what this crate now calls.

## [2.2.0] - 2026-08-15

### Added

- Added the `configure` command (alias `wizard`), running the account wizard by name.

  A bare `ortie` and any command needing an account offer it when they find no configuration, behind a welcome naming the file they looked for. The offer is a hook rather than a gate: the command carries on afterwards either way. Nothing prompts when stdin is not a terminal or `--json` is set.

- Added the `ORTIE_CONFIG` environment variable, read like `-c`, both now accepting a `:`-delimited list.
- Added the shared Pimalaya help footer, pointing at the bug tracker and the sponsoring page.

### Changed

- Changed a bare `ortie` to show the help when it finds a configuration, instead of always running the wizard.

  With no configuration it offers to create one, and `--account` with no subcommand shows the help too.

- Dropped the wizard's save-path prompt, writing where `-c` or ORTIE_CONFIG pointed, or to config.toml under $XDG_CONFIG_HOME/ortie.

  The account is still printed before the save is offered, and an existing file is still appended to rather than overwritten, after confirmation. The generated account takes a name the configuration does not already hold, suffixed until free, and claims `default = true` only when no other account does.

- Named what is missing in the three account resolution failures: the configuration path read, the accounts it holds, and the two ways to pick a default.

  They used to read Config file not found and Account not found.

- Bumped io-pim-discovery to 0.6 and pimalaya-stream to 0.2.

## [2.1.0] - 2026-08-11

### Added

- Added the `repl` command: a persistent session bound to one account that reads the secret store once and answers `token` and `auth` commands over stdin/stdout.

  One-shot commands re-read the secret store on every run, so a keyring that confirms disclosure per process prompts again and again.

  The REPL resolves the token once and holds it in memory for the life of the process, collapsing those prompts into a single unlock, plus one per refresh, which must persist a rotated refresh token.

  It shows a prompt on a terminal and uses a plain line protocol when piped (one flushed result per command on stdout, errors on stderr), so an application can drive it without reimplementing the OAuth flow.

  `auth get` and `auth resume` run against the same in-memory account, so a token they issue is immediately served by a following `token show`.

- Added the device authorization grant (RFC 8628).

  `grant = "device"` with `endpoints.device-authorization`. Interactive `auth get` polls; non-interactive / `--json` hands off to `auth resume <DEVICE_CODE>`.

- Added the headless client credentials grants, so OAuth-ignorant tools (a sync daemon, a cron job) can exec `ortie token show --auto-refresh` and always read a valid bearer token.

  `grant = "client-credentials"` (RFC 6749 section 4.4) authenticates with the existing `client-secret`.

  `grant = "client-credentials-jwt"` (RFC 7523 section 2.2, the Microsoft certificate credentials flow) authenticates with a JWT assertion signed by the new `client-key` (PKCS#8 or PKCS#1 PEM path), carrying the `x5t` thumbprint of the new `client-certificate` (PEM or DER path).

  Both run `auth get` headlessly in one shot; `auth resume` has nothing to resume and says so.

  Neither grant issues a refresh token, so auto-refresh (`token show --auto-refresh` and `token refresh`) branches per grant: refresh-token exchange where one exists, silent re-acquisition for the client credentials kinds, including when the stored token is missing, so the very first run needs no prior `auth get`.

  Each JWT re-acquisition mints a fresh 10 minute assertion (unique `jti`, key and certificate re-read from disk); assertions are never stored.

  A provider `invalid_client` on the JWT kind now hints that the certificate credential may be expired and need renewal.

- Added a welcome banner to the wizard, on stderr, framing what ortie is and where every field is documented.
- Added a keyring entry prompt to the wizard's storage step, seeded with the account name and used verbatim.

  It matches the Himalaya wizard, where the entry used to be namespaced under `ortie/` on your behalf.

- Offered to save the wizard's account to a config file, defaulting to `$XDG_CONFIG_HOME/ortie/config.toml`.

  The account is printed first and the save comes after it, so the prompt decides one thing only and declining leaves you the printed fragment.

  An existing file is appended to, never rewritten: the fragment is one `[accounts.<name>]` table, so the accounts and comments already in it are untouched. Appending to a file that already holds something is confirmed first, naming the path.

  A redirected stdout, or `--json`, prints without prompting at all, so `ortie >> <config>` is unchanged.

- Resolved issuers into concrete grants: a typed issuer URL, and a discovered OAuth issuer, are read through their RFC 8414 metadata instead of being emitted as a bare issuer comment.

  Every grant the metadata advertises is offered, so a server publishing both an authorization endpoint and a device authorization endpoint yields both flows, as RFC 8414 and RFC 8628 allow, and a machine with no browser can pick the device grant where a redirect is also possible.

- Offered the authorization server's `scopes_supported` in the scope multi-select, for an application not bound to a registered set of scopes.

### Changed

- Bumped io-oauth to 0.2.1, for the RFC 7523 support behind its `jwt-bearer` feature, and io-pim-discovery to 0.5, for the time-bounded discovery the wizard now runs.
- Stamped a refreshed or issued token with the local clock instead of relying on the server `Date` header.

  A missing `expires_in` defaults to one hour, so auto-refresh stays reliable across a long-lived session.

- Emitted keyring read commands as an exec-style array instead of a shell string, so no shell reinterprets an entry name.

  Write commands stay shell lines, since some rely on shell features (`$(cat)` on macOS), as do commands typed by hand.

- Ordered the wizard's storage strategies by what is installed, the credential provider CLIs found on your `PATH` leading.

  The ones that are not found are still offered, and say so: each is one package install away, and the commands written for it are correct either way.

- Bounded the wizard's discovery with a 6 second deadline, so one unreachable endpoint cannot stall the prompt.
- Reduced discovered grants by authorization server rather than by endpoint URL, so one server described by two mechanisms is offered once instead of twice.

  Gmail no longer asks you to choose between Mozilla autoconfig's legacy `accounts.google.com/o/oauth2/auth` + `www.googleapis.com/oauth2/v3/token` pair and the current one: the most authoritative mechanism wins, and an entry is labelled by its flow and services instead of its token endpoint.

  A pick list left with a single grant is no longer prompted for.

- Asked for the application before the scopes, since a registration is what decides which scopes can be requested.

  A public application now offers exactly the scopes it is registered for (Thunderbird on Google: Gmail, CardDAV and CalDAV), so a scope its client id was never verified for can no longer reach the authorization request and fail at consent.

  Dynamic registration picks its scopes before it registers, since they travel in the registration request.

- Derived the wizard's account name from the input (the first label of the domain or issuer host) instead of prompting for it; rename the `[accounts.<name>]` key by hand.
- Moved the wizard's guidance from the printed fragment into the stderr banner, so stdout now carries bare TOML.
- Probed the authorization server metadata once per wizard run, shared by the scope options and the dynamic registration decision, instead of only before the application step.
- Serialized the client id under `--json` even when left empty, matching the `client-id = ""` placeholder the TOML fragment already carried.

### Fixed

- Fired on-issue error hooks when the local device poll deadline expires (`DeviceCodeExpired` as `expired_token`).
- Made the manual `auth resume` command printed by `auth get` runnable as printed.

  Its state and PKCE verifier are single quoted and attached to their flag with `=`, so a value starting with `-` is not read as a flag and one starting with `~` is not expanded by your shell.

- Trimmed the auth-code resume input.
- Omitted the redirect, state and PKCE bodies from resume errors.

### Removed

- Removed the `auth discover` subcommand: bare `ortie` already runs the same wizard. Run `ortie` (it prompts for the email, server or issuer input).
- Removed hand-entry of OAuth 2.0 endpoints from the wizard, along with the "Enter OAuth 2.0 details manually" pick-list entry.

  The wizard configures only what it can discover; when nothing is found it stops and points at the sample configuration.

- Removed the prompts behind the wizard's custom application entry (client id, secret, scopes, redirection).

  If you registered an application yourself you are already editing the config, so the wizard emits the account with everything it resolved, leaves `client-id` empty, and explains what to fill in by hand. The storage step still runs, being independent of the application.

## [2.0.0] - 2026-07-17

### Added

- Added the account discovery wizard, run by bare `ortie` (alias of `auth discover`).

  Prompts for an email address, a server or an issuer URI, discovers the reachable OAuth 2.0 grants and prints the pick as a complete `[accounts.<name>]` fragment: valid TOML on stdout (`ortie >> <config>` appends it directly), or a JSON object with `--json`.

  Grants sharing a flow and endpoints are grouped into a single choice that merges their per-service scopes, so one token can cover several services (Microsoft's IMAP and SMTP, say) instead of one grant line per service.

  The application step then offers every way to obtain a client, most preferred first: dynamic registration (RFC 7591) when the provider advertises it in its RFC 8414 metadata, a well-known public application (Thunderbird for Google, Microsoft and Fastmail), or a custom entry.

  Dynamic registration registers ortie on the spot, falling back to a reverse-DNS private-use redirection scheme for providers like Fastmail whose registration accepts only those, which `auth get` then completes through a manual `auth resume`.

  It also fills the defaults a provider is known to need but discovery does not surface, such as Fastmail's RFC 8707 `resource` indicator and its scopes (without which Fastmail rejects the authorize request before any consent screen).

  It then lets you pick the scopes in a multi-select (the discovered set, plus any extra the provider is known to advertise), so you can trim or extend what the token is granted.

  The storage step plugs the token storage into a credential provider CLI known for your platform (secret-tool, kwallet-query, security, pass). Ortie never writes the config itself.

- Added the `grant` account config field.

  Selects the OAuth 2.0 grant flow run by the auth commands; defaults to `authorization-code`, the previous implicit behavior.

- Added the `extras` account config table.

  Parameters forwarded verbatim to the authorization request, for provider-specific options like Google's `access_type` and `prompt`, `login_hint`, or the RFC 8707 `resource` indicator.

- Added the token issuance time to the `token inspect` output.

### Changed

- Enabled PKCE by default with the S256 method, aligning with OAuth 2.1.

  The `pkce` config field accepts booleans (`true` = S256, `false` = off) and method strings (`"s256"`, `"plain"`); servers rejecting PKCE parameters need an explicit `pkce = false`.

- Changed the storage and hook command shapes.

  A string command runs through the platform shell with env-var expansion; an exec-style `[program, arg, ...]` array runs directly, without expansion. Configurations relying on env-var expansion inside array commands must switch to the string form.

- Made every `endpoints.*` config field optional.

  Each command checks the endpoints it actually needs, so `token show` works on a minimal account holding only `client-id` and the storage commands.

- Replaced the deprecated `--debug` and `--trace` CLI flags with `--log-level <level>` and `--log-file <path>`.

- Re-licensed the project from AGPL-3.0-only to dual MIT OR Apache-2.0.

### Removed

- Removed the library target.

  Ortie is now a pure CLI binary; library users should depend on [io-oauth](https://github.com/io-free/io-oauth) directly.

- Removed every non-TLS cargo feature (`oauth2`, its `rfc6749` alias, `command`, `cli`, `client`).

  The binary always builds with the full CLI included; remaining features are the TLS providers (`rustls-ring` default, `rustls-aws`, `native-tls`), `vendored` and `notify`.

## [1.1.0] - 2026-02-16

### Changed

- Replaced the default TLS feature `native-tls` by `rustls-ring`.

  Native TLS complicates the release process and produces heavier static binaries.

### Removed

- Removed direct keyring support, in favour of storage commands.

  What keyring support did behind the scenes was never clear to users, and it added complexity for it. A credential provider CLI does the same job, the way ortie itself exports the OAuth logic for other tools to call.

## [1.0.0] - 2026-02-12

### Added

- Added support for custom authorization parameters ([#4]).

### Changed

- Changed default cargo features to `native-tls`, `command`, `keyring` and `notify`.
- Made the redirection endpoint optional. If omitted, `http://127.0.0.1:0` is used by default, which will start the redirection server on a random port ([#3]).
- Replaced `on-issue-access-token` by `hooks.on-issue`.
- Replaced `on-refresh-access-token` by `hooks.on-refresh`.

### Fixed

- Fixed release build with `native-tls` and `keyring` features.

## [0.1.0] - 2025-10-24

### Changed

- Initialized the auth and token commands
- Replaced pimalaya tui by toolbox
- Bumped all dependencies

### Fixed

- Fixed CI and release builds

[#3]: https://github.com/pimalaya/ortie/issues/3
[#4]: https://github.com/pimalaya/ortie/issues/4

[unreleased]: https://github.com/pimalaya/ortie/compare/v3.1.0...master
[3.1.0]: https://github.com/pimalaya/ortie/compare/v3.0.0...v3.1.0
[3.0.0]: https://github.com/pimalaya/ortie/compare/v2.3.0...v3.0.0
[2.3.0]: https://github.com/pimalaya/ortie/compare/v2.2.0...v2.3.0
[2.2.0]: https://github.com/pimalaya/ortie/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/pimalaya/ortie/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/pimalaya/ortie/compare/v1.1.0...v2.0.0
[1.1.0]: https://github.com/pimalaya/ortie/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/pimalaya/ortie/compare/v0.1.0...v1.0.0
[0.1.0]: https://github.com/pimalaya/ortie/compare/root...v0.1.0
