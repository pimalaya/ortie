---
cairn: delta
id: two-level-tests
---

# Delta

## ADDED Requirements

### Requirement: Two test levels (packaging)
Unit tests SHALL live in the closing `mod tests` of the file whose items they test and need no network: a decision Ortie takes (the endpoint probe, the device poll pacing, the revoked token, a refresh rotated elsewhere, an error's code) SHALL be a function those tests call with its inputs. Integration tests SHALL live under tests/ and run the built binary on local files, the OS and the provider suites. A test file SHALL hold every helper it uses: no module is shared between test files.

## MODIFIED Requirements

### Requirement: Live provider suites (packaging)
The suites no longer share tests/common.rs with the mock suites: each holds the helpers it uses as every test file does, its README account read by its own `readme_account`.
