---
cairn: log
change: two-level-tests
landed: 2026-12-14
---

# Two test levels, first pass

The rows of cairn/changes/two-level-tests that no owner question holds landed (GUIDELINES tests-002, the family's rulings of 2026-12-14). The change stays active: its rows bound to Q1, Q2, Q3, Q6 and Q7 wait on the owner, with the stubs they run on. Nothing a user sees changes but the minimum Rust version.

## What landed

- Pure decisions out of production code, each unit tested in its file: src/account/check.rs `head_request`, `status_code`; src/auth/get.rs `assertion_claims`, `resume_line`; src/token/revoke.rs `revoked_token`; src/token/refresh.rs `rotated_elsewhere(sent, stored)`, the store read moving to `stored_elsewhere`; src/mcp.rs `next_poll` and `device_poll_due`, `poll_device` reading the clock once. New unit tests also pin `failure_reason`, `certificate_der`, the codes of a denied or expired device poll, an unregistered revocation code, a bare 403 or 429 at both endpoints, `auth resume -- -dc-test` and `alpn = []`. Each new test of a decision failed against the decision mutated.
- Deleted from tests/: 20 tests run on a loopback stub, each mapped to a U, P or D row (tasks.md), tests/token_revoke.rs whole, the stubs `listen`, `start_client_hello_catcher`, `alpn_offered` and `start_mock_with` of device_grant.rs.
- tests/common.rs deleted: each test file copies the helpers it uses (ruling 5); the live suites hold them at their top level.
- Live suites, compiled only, run by CI: `account_check_reaches_every_endpoint` in google.rs, microsoft.rs and fastmail.rs, and `device_auth_get_text_prints_the_resume`, `mcp_device_auth_get_stays_pending` in microsoft.rs.
- Inline-qualified paths replaced by imports in src/ and tests/ (`io_free::app!` included); src/mcp.rs's own `to_value` is now `output_value`.
- rust-version 1.92 (Cargo.toml, README, CHANGELOG), the version io-net-std declares.
- cairn/spec/packaging.md: Two test levels added; Live provider suites no longer share tests/common.rs.

## Checks

- Tests per binary, before and after, the same with default and all features: unit 45 to 62, account 15 to 12, auth_listen 15, client_credentials 7 to 4, codes 5, common 0 to gone, device_grant 6 to 1, disclosure 8, docs 1, exit 6, fastmail 1 to 2 ignored, first_run 10, google 2 to 3 ignored, mcp 16 to 14, microsoft 5 to 8 ignored, repl 11, token_inspect 3, token_refresh 4 to 2, token_revoke 5 to gone; 157 passed and 8 ignored before, 154 passed and 13 ignored after.
- `cargo fmt --check`, clippy `--all-targets -D warnings` with default and all features, `cargo deny check` and cairn/verify.sh clean. Nothing ran against a real account.
