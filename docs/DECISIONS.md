# Decisions

Architecture and product decisions for this repo, newest first. Add an entry whenever a choice is made that the PRD, SPEC or standards do not already settle. Never edit an old entry; if a decision changes, add a new entry that supersedes it.

## 2026-12-10: Revenue goes to the operator until a split is configured; one split per operator in v1

- Status: accepted
- Context: the project plan lets each operator configure a split, but does not say what happens to revenue before it does, or whether a split can change.
- Decision: an operator with no split receives all of its revenue. `configure` is accepted once per operator; changing a split is a starter issue that must apply to future revenue only. Rounding remainders go to the operator.
- Reason: usage reports must never fail because an operator has not configured a split, or power would stay on without being charged. Credits are computed when revenue arrives, so a later change can only affect future revenue.
- Consequences: `receive` loops over at most `MAX_RECIPIENTS` (20) entries per report.

## 2026-12-10: The revenue contract learns the meter contract after deployment

- Status: accepted
- Context: `meter` needs the `revenue` address to forward charges, and `revenue` must accept revenue only from `meter`.
- Decision: deploy `revenue(admin, token)`, then `meter(admin, token, revenue, gateway)`, then `revenue.set_meter_contract(meter)` once (admin, never changeable).
- Reason: breaks the circular dependency without a factory, as KoloCred did for its record and factory.
- Consequences: the deploy script runs the three steps in order; until step 3 every `receive` fails with `MeterContractNotSet`.

## 2026-12-10: A bad device signature fails the whole invocation

- Status: accepted
- Context: `env.crypto().ed25519_verify` traps on an invalid signature instead of returning a result.
- Decision: keep `BadSignature` (code 6) in the error table for clients, and rely on the host trap; nothing changes when a signature is bad.
- Reason: there is no cheaper or safer way to verify ed25519 on chain.
- Consequences: tests for a bad signature expect a failed invocation, not the typed error.

## 2026-12-10: Two audit advisories accepted until soroban-sdk upgrades

- Status: accepted
- Context: `cargo audit` reports RUSTSEC-2026-0387 (crypto-bigint 0.5.5) and RUSTSEC-2026-0620 (curve25519-dalek 4.1.3), both reached only through `soroban-env-host`, which runs in tests and tooling, never in the deployed wasm (`cargo tree --target wasm32v1-none -e normal -i` prints nothing for either). The meter's signature check runs in the host, not in the wasm.
- Decision: ignore both in `.cargo/audit.toml`, with the dependency path written there.
- Reason: the patched versions need a soroban-sdk release that does not exist yet.
- Consequences: remove each ignore as soon as soroban-sdk moves past it.

## 2026-12-10: Local Windows builds use the GNU toolchain

- Status: accepted
- Context: the maintainer's Windows machine has no Visual Studio C++ build tools.
- Decision: build and test locally with `1.100.0-x86_64-pc-windows-gnu` via `RUSTUP_TOOLCHAIN`; CI uses Linux and the pinned `1.100.0`.
- Reason: same compiler version, no extra install of several gigabytes.
- Consequences: documented in the README quick start; CI remains the reference build.

## 2026-12-10: Organization, owners and repo split

- Status: accepted
- Context: Solaroll is built by two people. The name was checked on 2026-12-10: no GitHub account or repo used it.
- Decision: GitHub organization `solaroll`, owned by OTimileyin, with akinyemi07 as a member. OTimileyin builds `solaroll-contracts` and `solaroll-meter-gateway`; akinyemi07 builds `solaroll-operator-web`. Each commits under their own account and noreply email.
- Reason: two people never change the same files at once, and each repo's history shows who built it.
- Consequences: pull requests from the other owner are reviewed and merged locally with `git merge --no-ff`.
