# Changelog

All notable changes to this repo are recorded here. The format follows Keep a Changelog.

## [Unreleased]

### Added

- M1: `revenue` with splits, `receive` from the meter contract, claims, admin and timed upgrades.
- M1: `meter` with registration, top-ups, usage reports signed by the device key with a replay check, charges capped at credit sent to `revenue`, `power_off`, tariffs, gateway change, admin and timed upgrades.
- M1 tests: signed, badly signed and replayed reports, the credit cap, `power_off` once, exact splits, claims and conservation over a full day.
- `scripts/deploy-testnet.sh` and the testnet ids in `deployments/testnet.json`.
- M0: full specification of the `meter` and `revenue` contracts in `SPEC.md`, including the signed usage message, the charge rule, `power_off`, splits, claims and conservation.
- `solaroll-types` with the shared constants, `usage_message`, `charge_for` and `valid_tariff`, with tests.
- Constructors and views for `meter` and `revenue`, with their error codes.
- CI: format, wasm build, clippy, size budgets, tests, coverage, dependency audit and secret scan.
