---
cairn: tasks
change: two-level-tests
---

# Tasks

- [ ] Owner rulings on Q1 to Q7 of proposal.md (what replaces a fake token endpoint: accounts only or an OAuth server container; "nothing sent" on a closed port; O1 through io-process; a credentialed Google refresh token; filesystem reads in src/ unit tests; client credentials on the weekly live suite only; closed-port rewrites)
- [x] Before counts: `nix develop --command cargo test` and `cargo test --all-features` with CARGO_INCREMENTAL=0, per binary recorded (unit 45, account 15, auth_listen 15, client_credentials 7, codes 5, common 0, device_grant 6, disclosure 8, docs 1, exit 6, fastmail 0 + 1 ignored, first_run 10, google 0 + 2 ignored, mcp 16, microsoft 0 + 5 ignored, repl 11, token_inspect 3, token_refresh 4, token_revoke 5; 157 passed and 8 ignored, the same with both feature sets), 2026-12-14
- [x] U src/account/check.rs: `head_request` and `status_code` (the inventory's `is_status_line`, returning the status the debug log names) out of `reach`; unit tests for the HEAD text, any HTTP status accepted, an SSH banner refused, and `endpoints` on a device account (account.rs 204, 296, 329 deleted)
- [x] U src/auth/get.rs: `assertion_claims` out of `request_client_credentials_token`, unit tested (iss, sub, no scope claim, a fresh URL-safe jti per call), and `certificate_der` on DER, PEM and a garbled PEM body (client_credentials.rs 184 deleted); the 600 s validity is the constant `JWT_ASSERTION_VALIDITY` handed to io-oauth's signing, whose exp is io-oauth's test, so no test pins the constant itself
- [x] U src/account.rs: `failure_reason` on an `Output` holding the token on stdout and no stderr, then a stderr (client_credentials.rs 364 deleted)
- [x] U src/error.rs: `AccessDenied` and `ExpiredToken` coded with their messages (device_grant.rs 170, 181 deleted); `UnsupportedTokenType` uncoded (token_revoke.rs 137 deleted); `a_bare_status_is_coded_with_its_messages_kept` over 403 and 429 at the token and revocation endpoints (token_revoke.rs 171 deleted)
- [x] U src/auth/get.rs and src/cli.rs: `resume_line` out of `execute_device`, and `auth resume -- -dc-test` parsed as the code, `auth resume -dc-test` refused (device_grant.rs 192 deleted)
- [x] U src/token/revoke.rs: `revoked_token` out of `execute`, both branches with their receipt (token_revoke.rs 95, 116 deleted)
- [x] U src/mcp.rs: `next_poll(now, interval, deadline, slow_down) -> (Duration, Instant)` used where the flow starts and after each pending or slowed poll, unit tested (mcp.rs 488 deleted)
- [x] U src/config.rs: the `alpn = []` case in the no-ALPN unit test (backs the D row token_refresh.rs 182)
- [x] P1 src/token/refresh.rs: `rotated_elsewhere(sent, stored) -> bool` pure, called by `stored_elsewhere` (the former `rotated_elsewhere` reading the store), unit tested both ways and on an empty store (token_refresh.rs 88 deleted)
- [x] P2 src/mcp.rs: `device_poll_due(now, next_poll, deadline) -> DevicePollDue` pure, `poll_device` reads the clock once and asks it, unit tested with the `device-code-expired` code (mcp.rs 515 deleted)
- [ ] O1 src/token/refresh.rs `TokenRefresh`: left for Q3 (its storage steps through io-process); token_refresh.rs 63 and repl.rs 73 keep their stubs
- [ ] O2 src/mcp.rs `McpAuthFlow`: left for Q3 as well, its token write being the same storage step as O1's (and Q1 for its integration counterpart); mcp.rs 351, 430, 462, 533, 686 keep `start_mock`
- [x] D deleted: client_credentials.rs 325; device_grant.rs 101, 120; token_refresh.rs 182; token_revoke.rs 152 (covering tests checked in the working trees, see D covers)
- [ ] D left: client_credentials.rs 128, 165, 292, 344 (Q6: their covers are tests/microsoft.rs `credentialed`, weekly only); device_grant.rs 138 (its cover names O1, not built)
- [ ] F to integration on a closed port: auth_listen.rs 376 and 527, disclosure.rs 100, 204 and 225: left for Q2 and Q7
- [ ] F per Q1: the exchange halves of auth_listen.rs 138, 279 and 334: left for Q1
- [ ] Fakes removed: done for account.rs `listen` (and `NOT_ALLOWED`), token_refresh.rs `start_client_hello_catcher` and `alpn_offered`, token_revoke.rs `start_mock` (the file deleted), device_grant.rs `start_mock_with` folded away with its rows; left with their owner rows: auth_listen.rs `start_mock` (Q1), client_credentials.rs `start_mock` (Q6), device_grant.rs `start_mock` (O1, Q3), disclosure.rs `start_counter` (Q2), mcp.rs `start_mock` (O2), repl.rs inline stub (O1), token_refresh.rs `start_mock` (O1); the 24 idle stubs pointing at 127.0.0.1:1 wait on Q2
- [x] Ruling 5: each test file copies the tests/common.rs helpers it uses (the live suites at their top level, imported by their `anonymous` and `credentialed` modules); tests/common.rs deleted, with its empty test binary
- [x] Seams removed from production: none to remove; no `#[cfg(test)]` item outside the closing test modules (src/account.rs gates its new test's imports with `cfg(unix)` inside the module)
- [x] Gap 5: anonymous `account_check_reaches_every_endpoint` in google.rs, microsoft.rs and fastmail.rs, compiled only (CI runs them)
- [x] Gap 6: anonymous `mcp_device_auth_get_stays_pending` in microsoft.rs, compiled only
- [x] Gap 7: anonymous `device_auth_get_text_prints_the_resume` in microsoft.rs, compiled only
- [ ] Gaps 1, 2, 4 per Q1 (OAuth container), gap 3 per Q4 (credentialed Google refresh)
- [x] Inline-qualified paths replaced by imports (GUIDELINES crate-004, the owner's rule): `io_free::app!` in src/app.rs (the earlier uncommitted edit), `serde_json::json!`, `serde_json::{from_str, from_slice, from_value, to_value, to_string}`, `tempfile::{NamedTempFile, tempdir}`, `url::Url`, `clap::Error`, `anyhow::Error`, `core::str::from_utf8`, `std::process::Child`, `std::io::BufReader`, `std::fs::*` and `url::form_urlencoded` in src/ and tests/; src/mcp.rs's own `to_value` renamed `output_value` so serde_json's can be imported
- [x] rust-version raised to 1.92 (Cargo.toml, README), io-net-std's own (its Cargo.toml at the locked b0f96da and on master); no CI job states an MSRV
- [x] Gate, 2026-12-14: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` with default and with all features; `cargo test` and `cargo test --all-features` 154 passed and 13 ignored each (unit 62, account 12, auth_listen 15, client_credentials 4, codes 5, device_grant 1, disclosure 8, docs 1, exit 6, fastmail 0 + 2, first_run 10, google 0 + 3, mcp 14, microsoft 0 + 8, repl 11, token_inspect 3, token_refresh 2); `cargo deny check` ok; cairn/verify.sh conformant; nothing run against a real account
- [x] Spec fold: cairn/spec/packaging.md (Live provider suites no longer share tests/common.rs; Two test levels added); token.md and mcp.md unchanged (no requirement moved)
- [x] Log entry cairn/log/2026-12-14-two-level-tests.md
- [ ] Status landed and archive, once the owner rows above are settled

## D covers

| Row | Covering repository | Covering test |
| --- | --- | --- |
| client_credentials.rs 325 `an_error_status_without_an_oauth_body_is_reported` | io-oauth | tests/rfc6749.rs `an_error_status_without_oauth_body_returns_its_status` |
| client_credentials.rs 325 | ortie | src/error.rs `another_status_is_left_uncoded` |
| device_grant.rs 101 `auth_get_json_then_resume_stores_token` | io-oauth | tests/rfc8628.rs `a_pending_authorization_polls_again_until_the_token_comes` |
| device_grant.rs 101 | ortie | tests/microsoft.rs `anonymous::device_auth_get_json` |
| device_grant.rs 120 `auth_get_reports_the_lifetime_and_the_interval_bounded` | io-oauth | src/rfc8628/auth.rs `a_lifetime_and_interval_out_of_range_are_capped`, `a_zero_interval_waits_one_second` (moved from tests/rfc8628.rs) |
| token_refresh.rs 182 `an_account_without_alpn_offers_none` | io-net-std | tests/net.rs `implicit_tls_negotiates_the_asked_alpn` |
| token_refresh.rs 182 | ortie | src/config.rs `tls_reaches_the_net_profile_and_alpn_the_session`, `an_account_naming_neither_offers_no_alpn_through_the_system_proxy` |
| token_revoke.rs 152 `a_refused_refresh_token_is_coded_grant_invalid` | ortie | src/error.rs `an_oauth_error_keeps_its_chain_and_carries_its_code` |
| mcp.rs 488 (bounds half) | io-oauth | tests/rfc8628.rs `a_device_lifetime_beyond_the_clock_range_does_not_panic` |
| client_credentials.rs 184 (signing half) | io-oauth | src/rfc7523/assertion.rs `assertion_signs_header_claims_and_verifiable_signature`, `x5t_thumbprint_matches_known_digest` (moved from tests/rfc7523.rs) |
| token_revoke.rs 95 (form body half) | io-oauth | src/rfc7009/revoke.rs `params_send_the_hint_and_client_id` (moved from tests/rfc7009.rs) |
