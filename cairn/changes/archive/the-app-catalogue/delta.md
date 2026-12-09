---
cairn: delta
change: the-app-catalogue
---

# Delta

Capabilities: config (cairn/spec/config.md) replaces "One TLS conversion, taking the ALPN list" with "The TLS table projects onto the net profile" and modifies "ALPN is a config key"; auth (cairn/spec/auth.md) modifies "Device grant runs".

## ADDED Requirements

### Requirement: The TLS table projects onto the net profile
The `tls` table of an account SHALL be pimalaya-config's `net::TlsConfig`: `provider` (`rustls` or `native-tls`) and `rustls.crypto` (`ring` or `aws`), each the first the build carries when omitted, and `cert`, a PEM certificate to trust beside the platform store, and MAY hold `client.cert` and `client.key`, a PEM client certificate presented when the server asks for one (mutual TLS) and its PEM private key (PKCS#8 under native-tls), both required once `client` is given; every path is shell-expanded. These keys are the ones every Pimalaya CLI spells alike (pimalaya-config cairn/spec/net.md). When the account is taken, the table SHALL be projected once, through pimalaya-config's `net::profile_view` with no proxy table, onto the one profile of the account's io-free-hosts `NetView`: every connection takes the environment's proxy (loopback and `no_proxy` hosts bypassing it, `https_proxy` then `all_proxy` for an endpoint offering an HTTP protocol through ALPN, `all_proxy` for any other), and each read waits at most 60 seconds. Every exchange and every `account check` probe SHALL run on that view through the catalogue of src/app.rs; no other code path SHALL build network settings from the configuration.

#### Scenario: Omitted TLS table
- GIVEN an account with no `tls` key
- WHEN a command connects to the token endpoint
- THEN the provider and the crypto are the first the binary was built with, and no extra certificate is trusted

## MODIFIED Requirements

### Requirement: ALPN is a config key
An account MAY declare `alpn`, the list of ALPN identifiers offered during the TLS handshake. An absent or empty list SHALL keep io-http's default, `["http/1.1"]`, which also tells io-free-hosts the endpoint is HTTPS, so the environment's `https_proxy` applies; a non-empty list replaces it. Both TLS providers offer it. It SHALL be set in one place, the OAuth session every exchange runs on, and the `account check` probes SHALL offer the same list, so no call site can negotiate an ALPN, or none, by accident. `account show` prints the list as configured.

### Requirement: Device grant runs
On a device account, `auth get` SHALL request device authorization, display the user code and verification URI (preferring `verification_uri_complete` when present), each defused by pimalaya-cli's `sanitize::text` in the text output,, and either poll to completion (interactive) or print the device response and hand off (non-interactive / `--json`), then write storage as the code grant does. `auth resume` SHALL interpret its positional as the device code, and the authorization-code-only flags (`--state`, `--pkce`, `--redirect-uri`) on a device account, or an empty device code, SHALL be refused as a refused command line, coded `usage-invalid` with exit 2. Account `extras` are not forwarded on the device authorization request.

The lifetime and the polling interval the server states SHALL be bounded before use, the lifetime capped at one hour and the interval kept between 1 and 60 seconds, 5 seconds more at each `slow_down`, and no wait SHALL outlast the lifetime: a server cannot make Ortie wait without end, nor poll without pause. The device response printed SHALL carry the bounded values, and nothing about the shell `auth get` ran in. A resume, handed the device code alone, polls every 5 seconds for 30 minutes. A poll lost to the network SHALL NOT end a wait run in-process (`auth get` in a terminal, `auth resume`): the interval doubles, capped at one minute and never lowered, until the lifetime (RFC 8628 section 3.5, io-oauth's device wait), while a refusal ends it at once.

## REMOVED Requirements

### Requirement: One TLS conversion, taking the ALPN list
Replaced by "The TLS table projects onto the net profile": the TLS settings and the ALPN list no longer meet in one handle, the first reaching the net profile, the second the OAuth session.
