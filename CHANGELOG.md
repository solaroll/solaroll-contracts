# Changelog

All notable changes to this repo are recorded here. The format follows Keep a Changelog.

## [Unreleased]

### Added

- M0: full specification of the `meter` and `revenue` contracts in `SPEC.md`, including the signed usage message, the charge rule, `power_off`, splits, claims and conservation.
- `solaroll-types` with the shared constants, `usage_message`, `charge_for` and `valid_tariff`, with tests.
- Constructors and views for `meter` and `revenue`, with their error codes.
- CI: format, wasm build, clippy, size budgets, tests, coverage, dependency audit and secret scan.
