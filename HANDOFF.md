# Handoff

The state of this repo for whoever works on it next, human or agent. Rewrite this file at the end of every working session; do not append a diary. Keep it under one screen.

Last updated: 2026-12-10

## Status

Owner accounts: the GitHub organization `solaroll` is owned by **OTimileyin** and **akinyemi07** (both owners). OTimileyin builds this repo and `solaroll-meter-gateway`, committing as `OTimileyin <279148355+OTimileyin@users.noreply.github.com>`; akinyemi07 builds `solaroll-operator-web` under his own account. No AI co-author lines; merges are done locally (`docs/standards/11-wave-launch.md`, Part A).

M0 bootstrap is done: `SPEC.md` covers both contracts in full, the workspace builds, each contract has its constructor, views and error codes with tests, and CI runs format, wasm build, clippy, size budgets, tests, coverage, audit and secret scan.

## Done in the last session

- `SPEC.md`: `meter` and `revenue` in full, the signed usage message, the charge rule, `power_off`, splits, claims, conservation and deployment order.
- `solaroll-types`: constants, `usage_message`, `charge_for`, `valid_tariff`, `PendingUpgrade`, with tests.
- Constructors: `revenue(admin, token)`, `meter(admin, token, revenue, gateway)`.
- Decisions: default split, deployment order, signature traps, two accepted audit advisories, Windows GNU builds.

## In progress

- Nothing uncommitted.

## Next step

M1, in this order (each a few small commits, spec already written): `revenue` (`set_meter_contract`, `configure`, `receive`, `claim`, views, admin and upgrades); `meter` (`register_meter`, `top_up`, `report_usage` with ed25519 and sequence checks, `set_tariff`, `set_gateway`, views, admin and upgrades); tests for signed usage (valid, bad signature, replay), charges capped at credit, `power_off`, an exact split, claims, and conservation; `scripts/deploy-testnet.sh` writing `deployments/testnet.json`; send the contract ids to akinyemi07 for `solaroll-operator-web`.

## Open questions

- Testnet asset: a test USDC issued by the deployer, as CropVane and KoloCred did, unless the owners prefer Circle's testnet USDC.
- The signed message has no network or contract id (SPEC.md, "Open questions").

## Things that will bite you

- On Windows, set `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu`; otherwise rustup starts downloading the MSVC toolchain. When a test uses another contract's crate as a dev-dependency, the Windows GNU linker can fail with "export ordinal too large"; use the linker wrapper per command, never in repo config.
- `meter` tests in M1 need the real token and the real revenue contract: register a Stellar Asset Contract and the revenue wasm in tests.
- Device signatures in tests: generate an ed25519 key with `ed25519-dalek` as a dev-dependency only, sign `usage_message`, never commit a key.

## Do not change without asking

- The repo and organization names, and the guarantees in `SPEC.md` ("What this design guarantees").
