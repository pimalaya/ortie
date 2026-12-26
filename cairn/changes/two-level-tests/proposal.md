---
cairn: change
id: two-level-tests
status: active
created: 2026-12-14
---

# Two test levels

## Why

GUIDELINES tests-002 (ruled 2026-12-14) and the owner's rulings 1 to 9 in io-free cairn/changes/family-two-level-tests: unit tests live in src/, touch no network and drive a coroutine by hand; integration tests live in tests/ and run production code through the public interface (here the ortie binary) against real implementations (the test accounts, a real server in a container, the OS: a loopback socket to a real peer, a temporary directory, the binary on local files); a hand-written peer on a loopback socket is a fake; production files hold no test code; a failure policy is a pure decision; an application's orchestration whose order matters is an app-owned io-free coroutine (ruling 6); a helper several test modules need is copied into each (ruling 5); integration gaps are filled (ruling 8).

Ortie is an application with no earlier inventory (the family proposal only noted "45 pure unit tests in src/, tests/ run the binary against loopback servers of its own OAuth flow, to recheck under ruling 2"). Rechecked here: every loopback peer the tests start is a hand-written stub (a `TcpListener` thread that reads a request and writes canned bytes), so each test that actually talks to one is a fake under ruling 2. The redirect listener of `auth get`, `auth listen` and `mcp` is ortie's own production code on loopback: a test that plays the browser against it reaches the real thing through the OS, so those rows are split in two, the listener half I and the token exchange half classified on its own.

Read at 9d48bcf, branch master. The working tree carries uncommitted edits to Cargo.lock, src/app.rs, src/error.rs, src/token/inspect.rs and src/token/refresh.rs (an io-net-std lock bump, `use io_free::app;`, and `crate::` imports in three test modules); they change no test and were not touched.

## Counts

Tests per location before (default features equal all features for the test set; the last log, cairn/log/2026-12-14-the-tables-need-no-network.md, records 157 passed and 8 ignored):

| Location | Tests |
| --- | --- |
| src/ (unit) | 45 |
| tests/account.rs | 15 |
| tests/auth_listen.rs | 15 (2 Linux only) |
| tests/client_credentials.rs | 7 |
| tests/codes.rs | 5 |
| tests/common.rs | 0 (shared module, also built as its own empty test binary) |
| tests/device_grant.rs | 6 |
| tests/disclosure.rs | 8 (3 Linux only) |
| tests/docs.rs | 1 |
| tests/exit.rs | 6 |
| tests/fastmail.rs | 1 (ignored, live) |
| tests/first_run.rs | 10 |
| tests/google.rs | 2 (ignored, live) |
| tests/mcp.rs | 16 |
| tests/microsoft.rs | 5 (ignored, live) |
| tests/repl.rs | 11 |
| tests/token_inspect.rs | 3 |
| tests/token_refresh.rs | 4 |
| tests/token_revoke.rs | 5 |
| Total | 165 (45 + 120) |

Five tests are split into two rows each (auth_listen 3, mcp 2), so tests/ gives 125 rows.

| Cat | src/ | tests/ | Total |
| --- | --- | --- | --- |
| pure unit (counted only) | 45 | 0 | 45 |
| D | 0 | 10 | 10 |
| U | 0 | 13 | 13 |
| H | 0 | 0 | 0 |
| F | 0 | 8 | 8 |
| C | 0 | 0 | 0 |
| O | 0 | 7 | 7 |
| P | 0 | 2 | 2 |
| G | 0 | 0 | 0 |
| I | 0 | 85 | 85 |
| K | 0 | 0 | 0 |
| Total | 45 | 125 rows (120 tests) | 170 |

Per file: account I12 U3; auth_listen I13 F5; client_credentials D5 U2; codes I5; device_grant D3 U3; disclosure I5 F3; docs I1; exit I6; fastmail I1; first_run I10; google I2; mcp I11 O5 P1 U1; microsoft I5; repl I10 O1; token_inspect I3; token_refresh O1 P1 I1 D1; token_revoke U4 D1.

- Pure unit 45: src/config.rs 14, src/json_schema.rs 6, src/account.rs 5, src/error.rs 4, src/auth/disclosure.rs 4, src/token/inspect.rs 3, src/account/show.rs 3, src/cli.rs 2, src/token/refresh.rs 2, src/account/check.rs 1, src/auth/resume.rs 1. None touches the network or a seam. 15 of them read the local filesystem: src/config.rs 13 parse through a `tempfile::NamedTempFile` (`try_parse`, `load_sample`) or read README.md and config.sample.toml, src/cli.rs 2 call `take_account` on a missing path and on a tempfile (Q5).
- D 10: covered by a live account suite (Microsoft), by io-oauth's own tests, or by src/error.rs and src/config.rs unit tests; each row names the covering test.
- U 13: ortie's own mapping or rendering (the HEAD probe, the JWT claims, the revoked token choice, error codes, the printed resume line, the MCP poll pacing), rewritten as pure unit tests in the file's closing `mod tests`.
- H 0: no helper in tests/ drives a coroutine by hand; Q6 of the family has nothing to decide here.
- F 8: fake-peer tests whose target is none of U, O, P, C: five become integration on the binary with a closed port (127.0.0.1:1, the OS refusing), three (the authorization code exchange) wait on Q1.
- C 0: ortie owns no protocol coroutine; the OAuth coroutines are io-oauth's.
- O 7: two app-owned io-free coroutines to create, `TokenRefresh` (O1) and `McpAuthFlow` (O2).
- P 2: `rotated_elsewhere` (P1) and `device_poll_due` (P2) as pure decisions.
- G 0: no test installs a global allocator or logger.
- I 85: the binary on local files (tempdir config, `cat`/`tee` storage commands, closed ports), the OS (ortie's own redirect listener on loopback, a pty through util-linux `script`, signals), and the three live suites (8 tests on Google, Microsoft and Fastmail, ignored, run weekly by CI). 24 of the I rows start a fake peer they never reach (an idle stub or sink): it is dropped and the endpoint pointed at 127.0.0.1:1 (Q2).

## Tests

### tests/account.rs

No `mod common`: its own `run`, `run_layers`, `account` helpers. `listen` (127-156) is a hand-written HTTP answerer keeping each request head.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `account_list_prints_every_account_sorted_with_its_grant` (175) | binary on local files | I | OS: tempdir config |
| `account_check_reads_the_storage_and_sends_each_endpoint_a_head` (204) | loopback stub `listen` | U | src/account/check.rs `reach` (198-224): extract `head_request(url: &Url) -> String` (target, host, `Connection: close`) and `is_status_line(answer: &[u8]) -> bool` (any HTTP status counts); the rows and events order is already local; real reach is gap 5 |
| `a_failed_row_exits_3_and_keeps_the_others` (252) | binary on local files, closed port | I | OS: connection refused on 127.0.0.1:1 |
| `an_endpoint_the_grant_needs_is_coded_endpoint_missing` (296) | loopback stub `listen` | U | src/account/check.rs `endpoints` (169): a device account checks device-authorization (missing, coded) and token, never authorization |
| `an_answer_that_is_no_http_fails_the_endpoint` (329) | loopback stub `listen` (SSH banner) | U | `is_status_line(b"SSH-2.0-OpenSSH_9.9\r\n")` is false, with the message "The answer is no HTTP status line" |
| `the_token_row_tells_an_expired_token_apart` (349) | binary on local files | I | OS: tempdir config, no endpoint reached |
| `a_failed_storage_fails_the_token_row_uncoded` (382) | binary on local files | I | OS: failing read command |
| `an_unknown_account_name_is_coded_account_missing` (405) | binary on local files | I | OS |
| `the_tls_string_is_refused_as_a_wrong_type` (423) | binary on local files | I | OS (src/config.rs has the same check as a unit test; this pins the failure object) |
| `an_https_endpoint_row_names_the_tls_configured` (436) | binary on local files, closed port | I | OS |
| `a_failing_read_command_never_reports_its_stdout` (467) | binary on local files | I | OS: `cat; exit 1` storage command |
| `account_show_fills_the_defaults` (504) | binary on local files | I | OS |
| `account_show_prints_the_merged_layers` (566) | binary on local files | I | OS |
| `account_show_never_prints_a_raw_secret` (605) | binary on local files | I | OS |
| `account_show_text_labels_each_property_by_its_key` (643) | binary on local files | I | OS |

### tests/auth_listen.rs

`start_mock` (27-85) is a hand-written token endpoint answering every POST with a token and keeping each form body. The test plays the browser against ortie's real redirect listener (a `TcpStream` to the bound loopback port), which is production code reached through the OS.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `a_handed_off_flow_carries_its_redirect_uri` (113) | binary on local files, idle stub | I | OS: `auth get` hands off without a request |
| `a_handed_off_flow_is_listened_for_and_stored` (138), listener half | OS loopback: ortie's listener | I | a forged state answered 404, the right one 200, by the real listener |
| `a_handed_off_flow_is_listened_for_and_stored` (138), exchange half | loopback stub `start_mock` | F | the code, redirect URI and verifier reach a token endpoint and the token is stored: integration on a real OAuth server per Q1; without one, delete (the form body is io-oauth tests/rfc6749.rs `access_token_request::the_body_is_posted_as_a_form`, a real server reading the exchange is google.rs and fastmail.rs `auth_resume_rejected`) |
| `listen_is_refused_without_a_loopback_redirect_or_on_a_device_account` (217) | binary on local files, idle stub | I | OS |
| `an_https_loopback_redirect_is_not_listened_for` (241) | binary on local files, idle stub | I | OS |
| `a_handoff_on_stdin_is_listened_for_and_stored` (279), listener half | OS loopback: ortie's listener | I | the handoff read from stdin, the redirect caught by the real listener |
| `a_handoff_on_stdin_is_listened_for_and_stored` (279), exchange half | loopback stub `start_mock` | F | as the exchange half above (Q1) |
| `a_handoff_on_stdin_is_resumed` (334), refusal half | binary on local files | I | the handoff's state refuses a forged URI, coded `state-mismatch`, before any request |
| `a_handoff_on_stdin_is_resumed` (334), exchange half | loopback stub `start_mock` | F | the handoff file's verifier and redirect URI reach the exchange, text receipt printed: as above (Q1) |
| `a_repl_resume_takes_no_handoff_from_its_lines` (376) | loopback stub `start_mock` (the resume exchanges) | F | integration on local files: token endpoint on 127.0.0.1:1, the resume line fails and the next line still runs (the assertion is only that) |
| `a_repl_handoff_on_stdin_is_coded_stdin_taken` (392) | binary on local files, idle stub | I | OS |
| `an_interrupted_interactive_wait_prints_the_resume` (418, Linux) | OS: pty through `script`, SIGINT, idle stub | I | OS |
| `an_interrupted_repl_wait_ends_the_session` (474, Linux) | OS: pty through `script`, SIGINT, idle stub | I | OS |
| `without_the_handoff_flag_an_open_stdin_is_left_alone` (527) | loopback stub `start_mock` (the resume exchanges) | F | integration on local files: token endpoint on 127.0.0.1:1, the resume exits on its own while stdin stays open (assert the exit, not the stored token) |
| `a_redirection_the_config_lacks_or_cannot_listen_on_is_refused` (565) | binary on local files, idle stub asserting no body | I | OS: the coded refusal is reached before any request (Q2) |
| `a_command_line_refused_after_parsing_exits_2_coded` (612) | binary on local files, idle stub | I | OS |
| `a_command_line_the_grant_refuses_exits_2_coded` (632) | binary on local files, idle stub asserting no body | I | OS (Q2) |
| `the_handoff_flag_refuses_the_state_and_pkce_flags` (694) | binary on local files, idle stub | I | OS |

### tests/client_credentials.rs

`CapturedRequest` and `start_mock` (32-102) are a hand-written token endpoint answering one canned status and body, keeping head and body.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `token_show_reacquires_an_expired_client_credentials_token` (128) | loopback stub `start_mock` | D | tests/microsoft.rs `credentialed::client_credentials_token_show` (an expired store re-acquired and stored on Entra), src/token/refresh.rs `client_credentials_kinds_reacquire_even_with_a_stored_refresh_token`, io-oauth tests/client.rs `basic_credentials_are_form_encoded` (Basic header) |
| `token_show_acquires_when_storage_is_empty` (165) | loopback stub `start_mock` | D | tests/microsoft.rs `credentialed::client_credentials_token_show` (its first `token show` runs on an empty store) |
| `jwt_kind_mints_a_fresh_assertion_per_reacquisition` (184) | loopback stub `start_mock` | U | src/auth/get.rs `request_client_credentials_token` (626-704): extract the claims ortie builds (iss and sub the client id, aud the token endpoint, exp 600 s after iat, a fresh jti per call) into a pure function, and unit test `certificate_der` (705) on PEM armor and DER; signing and x5t are io-oauth tests/rfc7523.rs `assertion::assertion_signs_header_claims_and_verifiable_signature` and `x5t_thumbprint_matches_known_digest`; acceptance by a real server is tests/microsoft.rs `credentialed::client_credentials_jwt_token_show` |
| `invalid_client_on_the_jwt_kind_hints_certificate_renewal` (292) | loopback stub `start_mock` | D | tests/microsoft.rs `credentialed::client_credentials_jwt_renewal_hint` |
| `an_error_status_without_an_oauth_body_is_reported` (325) | loopback stub `start_mock` | D | io-oauth tests/rfc6749.rs `client_credentials::an_error_status_without_oauth_body_returns_its_status`, src/error.rs `another_status_is_left_uncoded`; nothing is written since the write follows a success only |
| `invalid_client_is_coded_client_invalid` (344) | loopback stub `start_mock` | D | tests/microsoft.rs `anonymous::client_credentials_rejected` (same code and message from Entra) |
| `a_failing_write_command_never_reports_its_stdout` (364) | loopback stub `start_mock` | U | src/account.rs `failure_reason` (379) on an `Output` whose stdout holds the token and stderr nothing: the program and exit status, never stdout (the read side stays I in account.rs) |

### tests/codes.rs

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `a_token_the_account_does_not_store_is_coded_token_missing` (40) | binary on local files | I | OS |
| `an_endpoint_the_account_does_not_configure_is_coded_endpoint_missing` (51) | binary on local files | I | OS |
| `a_redirect_of_another_state_is_coded_state_mismatch` (60) | binary on local files, closed port never reached | I | OS |
| `an_account_resolution_failure_carries_its_code` (106) | binary on local files | I | OS |
| `default_is_an_account_name_like_any_other` (122) | binary on local files | I | OS |

### tests/device_grant.rs

`start_mock` and `start_mock_with` (25-88) are a hand-written device authorization and token endpoint (`authorization_pending` once, then a token, or a canned refusal), counting polls.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `auth_get_json_then_resume_stores_token` (101) | loopback stub `start_mock` | D | io-oauth tests/rfc8628.rs `a_pending_authorization_polls_again_until_the_token_comes`, tests/microsoft.rs `anonymous::device_auth_get_json` (the JSON handoff from a real device endpoint); the poll to a token needs an approval (gap 2) |
| `auth_get_reports_the_lifetime_and_the_interval_bounded` (120) | loopback stub `start_mock_with` | D | io-oauth tests/rfc8628.rs `a_lifetime_and_interval_out_of_range_are_capped` and `a_zero_interval_waits_one_second` (ortie prints `lifetime()` and `poll_interval()` as they are) |
| `repl_auth_get_resume_then_token_show` (138) | loopback stub `start_mock` | D | O1 (the session holds a token before its write, `Account::write_to_storage`), tests/repl.rs I rows (one account held in memory across lines), io-oauth polling as above |
| `a_denied_device_is_coded_permission_denied` (170) | loopback stub `start_mock_with` | U | src/error.rs: `Oauth20AccessTokenErrorCode::AccessDenied.code()` is `PermissionDenied`, `oauth_error` message "Issue access token error (code access_denied)" |
| `an_expired_device_code_is_coded_device_code_expired` (181) | loopback stub `start_mock_with` | U | src/error.rs: `ExpiredToken.code()` is `DeviceCodeExpired`, same message shape |
| `the_printed_resume_takes_a_code_beginning_with_a_dash` (192) | loopback stub `start_mock` | U | src/auth/get.rs `execute_device` (497-530): extract `resume_line(invocation, device_code) -> String` ending in `auth resume -- 'dc-test'`, and a src/cli.rs unit test parsing `auth resume -- -dc-test` as the code |

### tests/disclosure.rs

`start_counter` (32-48) is a sink: it accepts and drops connections, counting them.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `a_json_sign_in_without_the_flag_is_refused_before_anything_is_sent` (100) | loopback sink `start_counter` (count 0) | F | integration on local files: endpoints on 127.0.0.1:1; `agreement-missing` (rather than an unreachable device endpoint) proves the refusal came first (Q2) |
| `the_flag_agrees_and_the_json_handoff_is_unchanged` (123) | binary on local files, idle sink | I | OS |
| `a_piped_text_sign_in_prints_the_disclosure_before_the_request` (141) | binary on local files, idle sink | I | OS |
| `another_client_signs_in_without_the_disclosure` (168) | binary on local files, idle sink | I | OS |
| `a_repl_line_is_refused_and_the_next_one_runs` (181) | binary on local files, idle sink | I | OS |
| `a_terminal_is_asked_and_a_no_cancels` (204, Linux) | pty through `script`, sink (count 0) | F | integration: pty and 127.0.0.1:1; "Sign-in cancelled" rather than an unreachable endpoint proves nothing was sent |
| `a_terminal_yes_goes_on_to_the_request` (225, Linux) | pty through `script`, sink (count at least 1) | F | integration: pty and 127.0.0.1:1; the failure naming the unreachable device endpoint proves the request went out |
| `a_repl_in_a_terminal_is_refused_without_asking` (241, Linux) | pty through `script`, idle sink | I | OS |

### tests/docs.rs, tests/exit.rs, tests/first_run.rs, tests/token_inspect.rs

All binary on local files (tempdir home or config, no socket): I, kept.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| docs.rs `the_readme_header_block_prints_what_it_shows` (29) | binary on local files | I | OS: README block run on a stored token |
| exit.rs `a_refused_command_line_under_json_prints_the_usage_failure_object` (32) | binary | I | OS |
| exit.rs `a_refused_command_line_without_json_is_clap_rendering_on_stderr` (51) | binary | I | OS |
| exit.rs `a_json_word_after_the_separator_leaves_the_refusal_on_stderr` (63) | binary | I | OS |
| exit.rs `help_under_json_is_no_failure` (75) | binary | I | OS |
| exit.rs `a_refused_pkce_verifier_is_not_echoed` (87) | binary | I | OS (src/auth/resume.rs has the parser half as a unit test) |
| exit.rs `a_log_file_that_cannot_be_opened_is_a_failure_object` (107) | binary on local files | I | OS |
| first_run.rs `a_bare_invocation_prints_the_help_when_a_configuration_exists` (53) | binary on local files | I | OS |
| first_run.rs `a_bare_invocation_prints_the_help_over_a_broken_configuration` (65) | binary on local files | I | OS |
| first_run.rs `a_bare_invocation_under_json_is_a_refused_command_line` (76) | binary on local files | I | OS |
| first_run.rs `a_bare_invocation_without_configuration_names_the_missing_path` (91) | binary on local files | I | OS |
| first_run.rs `a_json_caller_gets_the_missing_configuration_as_the_failure_object` (104) | binary on local files | I | OS |
| first_run.rs `a_config_path_holding_a_colon_is_one_path` (119) | binary on local files | I | OS |
| first_run.rs `several_default_accounts_are_refused_naming_them` (132) | binary on local files | I | OS (src/cli.rs has the unit twin) |
| first_run.rs `an_unknown_account_lists_the_ones_held` (148) | binary on local files | I | OS |
| first_run.rs `the_config_environment_variable_is_not_read` (161) | binary on local files | I | OS |
| first_run.rs `an_mcp_server_missing_its_configuration_leaves_stdout_empty` (183) | binary on local files | I | OS |
| token_inspect.rs `a_token_past_its_lifetime_reads_expired_in_both_forms` (48) | binary on local files | I | OS |
| token_inspect.rs `a_live_token_expires_its_lifetime_after_its_issue` (62) | binary on local files | I | OS |
| token_inspect.rs `a_token_stored_without_its_issue_time_expires_unknown` (79) | binary on local files | I | OS |

### tests/google.rs, tests/microsoft.rs, tests/fastmail.rs

The live suites, `#[ignore]`, run weekly and by hand by CI (cairn/spec/packaging.md): I, kept.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| google.rs `anonymous::auth_resume_rejected` (39) | account Google, made-up client | I | Google token endpoint refuses a made-up code, coded `client-invalid` |
| google.rs `anonymous::token_revoke_rejected` (62) | account Google, made-up token | I | Google revocation endpoint refuses, store kept |
| microsoft.rs `anonymous::device_auth_get_json` (31) | account Microsoft, README client | I | real device authorization handoff |
| microsoft.rs `anonymous::client_credentials_rejected` (53) | account Microsoft, made-up secret | I | Entra refuses, coded `client-invalid` |
| microsoft.rs `credentialed::client_credentials_token_show` (149) | account Microsoft, test tenant | I | issue, serve again, re-acquire on expiry, store |
| microsoft.rs `credentialed::client_credentials_jwt_token_show` (169) | account Microsoft, test tenant | I | JWT kind issued, a second mint accepted |
| microsoft.rs `credentialed::client_credentials_jwt_renewal_hint` (188) | account Microsoft, unregistered certificate | I | `invalid_client` with the renewal hint |
| fastmail.rs `anonymous::auth_resume_rejected` (20) | account Fastmail, README client | I | Fastmail refuses a made-up code, described |

### tests/mcp.rs

`start_mock` and `start_mock_with` (32-116) are a hand-written device and token endpoint (`authorization_pending` a set number of times, then a token), keeping token bodies. `Server` (128-212) drives the real `ortie mcp` over stdin and stdout; `redirect` (230-249) plays the browser against ortie's real MCP redirect listener.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `the_gates_list_what_a_tool_may_do` (276) | binary on local files, idle stub | I | OS: `token_revoke` fails before any request (empty store) |
| `allow_revoke_alone_is_refused` (337) | binary on local files, idle stub | I | OS |
| `a_code_flow_is_captured_exchanged_and_stored` (351), listener half | OS loopback: ortie's MCP listener | I | the redirect caught by the real listener, page 200 |
| `a_code_flow_is_captured_exchanged_and_stored` (351), exchange half | loopback stub `start_mock` | O | O2 `McpAuthFlow`: captured code exchanged (yield answered by hand with a token body), token written, status `issued` with the receipt, no secret printed |
| `the_google_data_disclosure_is_agreed_by_the_server_flag` (396) | binary on local files, idle stub | I | OS: no request is sent by a code `auth_get` |
| `a_redirect_no_listener_catches_is_resumed_from_its_uri` (430) | loopback stub `start_mock` | O | O2: an uncaptured redirect resumed from its URI, the exchange yield answered by hand, status `issued` |
| `a_device_flow_is_polled_to_the_token` (462) | loopback stub `start_mock` | O | O2 device branch: one `authorization_pending` then a token, status `issued`, no device code printed |
| `a_device_flow_bounds_the_lifetime_and_the_interval_of_the_server` (488, 64-bit) | loopback stub `start_mock_with`, 2 s of real sleep | U | src/mcp.rs (500-505, 762-770): extract `next_poll(now: Instant, interval: Duration, deadline: Instant, slow_down: bool) -> (Duration, Instant)`; the bounds themselves are io-oauth tests/rfc8628.rs `a_lifetime_and_interval_out_of_range_are_capped` and tests/client.rs `a_device_lifetime_beyond_the_clock_range_does_not_panic` |
| `a_device_flow_past_its_deadline_is_coded_device_code_expired` (515) | loopback stub `start_mock_with` | P | P2 `device_poll_due` |
| `a_request_not_echoing_the_state_does_not_end_the_flow` (533), listener half | OS loopback: ortie's MCP listener | I | a forged state answered 404, status still `pending` |
| `a_request_not_echoing_the_state_does_not_end_the_flow` (533), exchange half | loopback stub `start_mock` | O | O2: the right redirect after a forged one exchanges once |
| `a_new_flow_stops_the_listener_of_the_old_one` (562) | OS loopback, idle stub | I | OS: the first listener's port refuses once a second flow starts |
| `a_new_flow_binds_the_configured_port_again` (588) | OS loopback, idle stub | I | OS: a configured port bound again three times |
| `an_unknown_argument_or_tool_is_refused` (610) | binary, idle stub | I | OS |
| `a_missing_or_mistyped_argument_is_refused_as_usage` (644) | binary, idle stub | I | OS |
| `an_https_loopback_redirect_is_not_captured` (670) | binary, idle stub | I | OS |
| `a_mis_pasted_uri_leaves_the_flow_pending` (686) | loopback stub `start_mock` | O | O2: a garbled URI (`usage-invalid`) and another state (`state-mismatch`) keep `pending`, the right URI then exchanges once |
| `token_inspect_never_reports_a_failing_read_command_stdout` (724) | binary on local files, idle stub | I | OS |

### tests/repl.rs

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `piped_json_session_prints_errors_on_stdout` (40) | binary on local files, closed port | I | OS |
| `a_failed_refresh_write_keeps_the_issued_token_in_session` (73) | loopback stub inline (74-103) | O | O1 `TokenRefresh`: the issued token is cached in the session before the write command, a failed write is returned and `token show` serves the new token |
| `lines_are_split_as_a_shell_splits_them` (146) | binary on local files | I | OS |
| `a_piped_session_has_no_prompt_and_reads_storage_once` (201) | binary on local files | I | OS: counting storage command |
| `a_line_json_flag_applies_to_that_line` (217) | binary on local files | I | OS |
| `a_session_flag_on_a_line_is_refused_by_name` (241) | binary on local files | I | OS |
| `a_comment_line_is_skipped_and_prefixes_are_inferred` (265) | binary on local files | I | OS |
| `the_help_goes_to_stderr_in_a_json_session` (283) | binary on local files | I | OS |
| `a_line_takes_the_whole_grammar` (309) | binary on local files, closed port | I | OS |
| `a_nested_session_is_refused_coded` (350) | binary on local files | I | OS |
| `a_version_line_prints_the_version` (372) | binary on local files | I | OS |

### tests/token_refresh.rs

`start_mock` (28-54) refuses every refresh as `invalid_grant`, first writing a rotated token to the store; `start_client_hello_catcher` (114-138) and `alpn_offered` (140-177) read a TLS ClientHello by hand.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `a_refresh_another_process_won_takes_the_token_it_stored` (63) | loopback stub `start_mock` writing the store | O | O1 `TokenRefresh`: the exchange yield answered `invalid_grant`, the storage read yield answered with a rotated token, that token taken and kept in the session, for `token show` and `token refresh` |
| `a_refused_refresh_with_an_unchanged_store_stays_refused` (88) | loopback stub `start_mock` | P | P1 `rotated_elsewhere`: the same refresh token in store is a refusal coded `grant-invalid` |
| `an_unreachable_refresh_is_named_a_refresh` (106) | binary on local files, closed port | I | OS: connection refused, "Refresh access token error" |
| `an_account_without_alpn_offers_none` (182) | loopback ClientHello catcher | D | src/config.rs `tls_reaches_the_net_profile_and_alpn_the_session` and `an_account_naming_neither_offers_no_alpn_through_the_system_proxy` (add the `alpn = []` case there), io-net-std tests/net.rs `implicit_tls_negotiates_the_asked_alpn` (the session's ALPN on the wire) |

### tests/token_revoke.rs

`start_mock` (22-79) answers every POST with one canned status and body, keeping form bodies.

| Test | Today | Cat | Target |
| --- | --- | --- | --- |
| `the_refresh_token_is_revoked_and_storage_kept` (95) | loopback stub `start_mock` | U | src/token/revoke.rs `execute` (38-49): extract `revoked_token(token) -> (TokenKind, &str, Oauth20TokenTypeHint)`, the refresh token when stored; the form body is io-oauth tests/rfc7009.rs `revoke::params_send_the_hint_and_client_id`; the store is never written by `token revoke` (no write call on that path) |
| `without_a_refresh_token_the_access_token_is_revoked` (116) | loopback stub `start_mock` | U | `revoked_token` on a token without refresh token |
| `a_rejected_revocation_fails_with_its_code` (137) | loopback stub `start_mock` | U | src/error.rs: `oauth_error("Revoke token error", &Oauth20TokenRevokeErrorCode::UnsupportedTokenType, ..)` uncoded, message with the code; a real rejection is google.rs `anonymous::token_revoke_rejected` |
| `a_refused_refresh_token_is_coded_grant_invalid` (152) | loopback stub `start_mock` | D | src/error.rs `an_oauth_error_keeps_its_chain_and_carries_its_code` (same message and description) |
| `a_bare_403_or_429_is_coded_by_its_status` (171) | loopback stub `start_mock` | U | extend src/error.rs `a_bare_status_is_coded_with_its_messages_kept` to 403 (`permission-denied`) and to `Oauth20TokenRevokeError::Status(403 and 429)` |

### Orchestrations and decisions (ruling 6, rule P)

- O1 `TokenRefresh`, an app-owned io-free coroutine in src/token/refresh.rs replacing the body of `TokenRefreshCommand::refresh` (114-181) and `rotated_elsewhere` (195-209): (1) yield the io-oauth refresh exchange; (2a) on success keep the sent refresh token when the answer rotates none, stamp `issued_at`, cache the token in the session, then yield the storage write command with the token JSON on stdin, a failed write returned after the cache; (2b) on `invalid_grant` yield the storage read command and take the stored token when P1 says another process rotated it, else fail coded `grant-invalid`. The storage commands run through io-process (ortie already depends on io-process-std) instead of `std::process` in src/account.rs `read_storage` and `write_to_storage` (Q3). Rows: token_refresh.rs 63, repl.rs 73.
- O2 `McpAuthFlow`, an app-owned io-free coroutine in src/mcp.rs over today's `McpFlow` state (none, pending code or device, issued, failed): `auth_get` stops the previous flow's listener, binds the redirect (or keeps it uncaptured) or yields the device authorization request; a captured redirect or an `auth_resume` URI is checked against the state, a garbled URI or another state keeping `pending`; the code exchange is yielded, then the storage write, then `issued` with the receipt; the device branch yields polls paced by `next_poll` and P2 until a token or a refusal. Rows: mcp.rs 351 (exchange), 430, 462, 533 (exchange), 686.
- P1 `rotated_elsewhere(sent: &str, stored: Option<&str>) -> bool` in src/token/refresh.rs: true when the store's refresh token is another than the one refused. Row: token_refresh.rs 88.
- P2 `device_poll_due(now: Instant, next_poll: Instant, deadline: Instant) -> DevicePollDue` with `DevicePollDue::{Wait, Poll, Expired}` in src/mcp.rs (735-751 today): a deadline passed is `Expired` (coded `device-code-expired`) without a request. Row: mcp.rs 515.

## Test-only code in production files

| File | Lines | Count | What removing it needs |
| --- | --- | --- | --- |
| none | | 0 | |

Total: 0 lines. The eleven `#[cfg(test)]` items are each the closing `mod tests` of their file (src/account.rs 421, src/account/check.rs 510, src/account/show.rs 530, src/auth/disclosure.rs 230, src/auth/resume.rs 249, src/cli.rs 193, src/config.rs 273, src/error.rs 292, src/json_schema.rs 63, src/token/inspect.rs 139, src/token/refresh.rs 211); no test-only constructor, variant, constant, environment hook or scripted module exists in src/.

## Fakes in tests/

| File | Lines | Stands in for | Fate |
| --- | --- | --- | --- |
| tests/account.rs `listen` | 127-156 (30) | an OAuth endpoint answering `HEAD` | deleted: U rows on `head_request`, `is_status_line`, `endpoints`; gap 5 |
| tests/auth_listen.rs `start_mock` | 27-85 (59) | a token endpoint | deleted with the three exchange halves per Q1 (or replaced by the container of Q1); idle uses point at 127.0.0.1:1 |
| tests/client_credentials.rs `CapturedRequest`, `start_mock` | 32-102 (71) | a token endpoint | deleted: D and U rows; the file goes once its seven rows are handled |
| tests/device_grant.rs `start_mock`, `start_mock_with` | 25-88 (64) | a device authorization and token endpoint | deleted: D and U rows; the file goes |
| tests/disclosure.rs `start_counter` | 32-48 (17) | a sink counting connections | deleted: closed port 127.0.0.1:1 (Q2) |
| tests/mcp.rs `start_mock`, `start_mock_with` | 32-116 (85) | a device and token endpoint | deleted: O2 and P2 by hand, U `next_poll`; idle uses point at 127.0.0.1:1 |
| tests/repl.rs inline stub in `a_failed_refresh_write_keeps_the_issued_token_in_session` | 74-103 (30) | a token endpoint rotating the refresh token | deleted: O1 by hand |
| tests/token_refresh.rs `start_mock` | 28-54 (27) | a token endpoint refusing and a concurrent process writing the store | deleted: O1 and P1 |
| tests/token_refresh.rs `start_client_hello_catcher`, `alpn_offered` | 114-177 (64) | a TLS server reading the ClientHello | deleted: D row |
| tests/token_revoke.rs `start_mock` | 22-79 (58) | a revocation and token endpoint | deleted: U and D rows; the file goes |

Total: about 505 lines. tests/common.rs (169 lines: `KEY_PEM`, `write_config`, `ortie`, `ortie_with_input`, `json_failure`, `stored`, `readme_account`, `env_var`, `require_env`, `env_file`) is no fake but a helper shared by 14 test modules; under ruling 5 each remaining module copies the helpers it uses and tests/common.rs goes (which also removes its empty test binary). cairn/spec/packaging.md names tests/common.rs as shared "with the mock suites" and folds accordingly.

## Integration gaps

Behaviour no test covers against a real implementation once the fakes go (ruling 8):

1. The authorization code exchange end to end (`auth get` then `auth listen` or `auth resume` exchanging a real code, `mcp` `auth_get` then the captured exchange, the token stored): a real code needs a consent in a browser, which no test account automates. Covered only by a real OAuth server in a container whose login the test can drive over HTTP (Keycloak, Dex with a static password connector, Ory Hydra with its login and consent API), which the family has none of (Q1).
2. The device grant polled to a token: needs an approval; the same container (Keycloak and Dex implement RFC 8628) or none (Q1).
3. A refresh token exchanged against a real server, and its rotation: needs a stored refresh token from a consent; a credentialed Google module (pimalaya.org Workspace) reading a refresh token from a CI secret would cover `token refresh` and `token show` auto-refresh, or the container of Q1 (Q4).
4. A successful revocation (`token revoke` of a real refresh token, the store kept): same as 3; revoking the CI secret's token kills it, so this needs a token issued by the test itself, hence the container (Q1, Q4).
5. `account check` reaching real endpoints: add an anonymous test per live suite (google.rs, microsoft.rs, fastmail.rs) running `account check` on the README account with a made-up token, every endpoint row passing (a `HEAD` answered with any status), touching no account.
6. MCP on a real device endpoint: add `anonymous` coverage in microsoft.rs of `mcp --allow-write` `auth_get` on the README Graph account (device kind, a user code, status `pending`, no secret printed), touching no account.
7. The text device handoff on a real server: extend microsoft.rs `anonymous::device_auth_get_json` (or a twin) to the text output's `auth resume -- '<code>'` line.

## Questions for the owner

- Q1. What replaces a fake token endpoint: the test accounts only (Google, Microsoft, Fastmail; their anonymous refusals plus Microsoft's credentialed client credentials, so no flow needing a consent runs headless and the three exchange halves of auth_listen.rs are deleted), or a real OAuth server in a local container (Keycloak, Dex, Ory Hydra image), which the family does not have yet and which would also close gaps 1, 2 and 4 and give O2 an integration counterpart? Rows waiting: auth_listen.rs 138, 279 and 334 exchange halves (F).
- Q2. "Nothing was sent" without a peer: the rewrite points endpoints at 127.0.0.1:1 and reads the failure code (a refusal coded before the network rather than a connection error) as the proof. Accept, or keep a bound but never answering `TcpListener` whose `accept` the test polls non-blocking (the OS only, no scripted reply), which still is a test-written socket? Rows: disclosure.rs 100, 204, 225; auth_listen.rs 565 and 632 (they assert an empty body list today).
- Q3. O1 moves the storage commands from `std::process` to io-process yields so `TokenRefresh` can be driven by hand; accept that scope, or keep `std::process` and test only P1 (losing the cache before write and the read after a refusal as orders under test)?
- Q4. A credentialed Google module holding a consented refresh token as a CI secret, for `token refresh` (gap 3)? It cannot cover revocation without killing the secret.
- Q5. src/config.rs (13) and src/cli.rs (2) unit tests read the local filesystem (tempfile, README.md, config.sample.toml); tests-002 forbids only the network. Keep them, or parse strings through pimalaya-config's loader where it takes text?
- Q6. The client credentials rows become D on tests/microsoft.rs `credentialed`, which CI runs weekly and on release, not on push; ortie then has no per-push test of the client credentials path beyond U and the refresh decision. Accept?
- Q7. A row whose real target is the binary's behaviour with a server answering (for example `a_repl_resume_takes_no_handoff_from_its_lines`) is rewritten on a closed port, so the line fails instead of succeeding; the assertion (the next line runs) holds either way. Accept the weaker setup?
