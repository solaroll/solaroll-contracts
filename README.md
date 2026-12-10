# solaroll-contracts

Soroban smart contracts for **Solaroll**: pay-as-you-go solar on Stellar. Households prepay for electricity in USDC; a smart meter stays on while they have credit and turns off when it runs out; the mini-grid operator and its investors are paid as power is used.

## Why households and investors can trust it

- **Only the meter decides usage.** A usage report counts only if the meter's own device key signed it, and each report's sequence number must increase, so the gateway cannot invent, change or replay usage.
- **Never more than your credit.** A charge is capped at the meter's remaining credit.
- **Power goes off only when credit runs out.** `power_off` is emitted exactly when a report takes credit to zero.
- **Splits add up exactly.** Every unit charged lands with a recipient; rounding remainders go to the operator.
- **Nothing personal on chain.** A meter is linked to a household's Stellar address only.

## Contracts

```mermaid
flowchart LR
  Household -->|top_up| Meter[meter]
  Device[meter device] -->|signed usage| Gateway[solaroll-meter-gateway]
  Gateway -->|report_usage| Meter
  Meter -->|charge| Revenue[revenue]
  Revenue -->|claim| Operator
  Revenue -->|claim| Investors
```

| Contract | Path | What it does |
| --- | --- | --- |
| `meter` | [`contracts/meter`](contracts/meter) | Meters, household credit, top-ups, signed usage reports, charges and `power_off` |
| `revenue` | [`contracts/revenue`](contracts/revenue) | Each operator's split, revenue from the meter contract, and claims |
| `solaroll-types` | [`crates/types`](crates/types) | Shared constants, the signed usage message and `charge_for`, the one place a charge is computed |

The full interface (functions, storage, errors, events and rules) is in [`SPEC.md`](SPEC.md).

## Status

| Milestone | State |
| --- | --- |
| M0 bootstrap: spec, workspace, constructors, CI | done |
| M1 contracts: signed usage, charges, power_off, splits, claims, testnet deploy | done; ids in [`deployments/testnet.json`](deployments/testnet.json) |
| M2 gateway and simulator, M3 operator web | in progress |
| M4 Wave-ready: threat model and Wave issues | done in the contracts and gateway repos |

Not audited. Testnet only; do not use with real funds. Threat model: [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md). See [`HANDOFF.md`](HANDOFF.md) for the current state and the next step.

## Quick start

Requirements: [Rust via rustup](https://rustup.rs) and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli) 28.1.0. `rust-toolchain.toml` makes rustup install Rust 1.100.0 with the `wasm32v1-none` target on first use.

```bash
git clone https://github.com/solaroll/solaroll-contracts.git
cd solaroll-contracts
stellar contract build --locked     # wasm in target/wasm32v1-none/release/
cargo test                          # needs the wasm above: meter tests load it
cargo clippy --all-targets -- -D warnings
python3 scripts/check-wasm-sizes.py # compare with size-budgets.json
```

On Windows without the Visual Studio C++ build tools, use the GNU toolchain for the same Rust version:

```powershell
rustup toolchain install 1.100.0-x86_64-pc-windows-gnu --target wasm32v1-none --component rustfmt --component clippy
$env:RUSTUP_TOOLCHAIN = "1.100.0-x86_64-pc-windows-gnu"
```

## Contributing

Read [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md). Change `SPEC.md` first, in its own commit, then the code and tests. Report security problems privately through the Security tab ([`SECURITY.md`](SECURITY.md)).

## Documents

| Document | What it holds |
| --- | --- |
| [`docs/PRD.md`](docs/PRD.md) | What the product must do and for whom |
| [`docs/PROJECT_PLAN.md`](docs/PROJECT_PLAN.md) | Every repo, milestones and starter issues |
| [`SPEC.md`](SPEC.md) | This repo's specification |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Components, trust boundaries and state |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Dated decisions |
| [`docs/standards/`](docs/standards/) | Engineering standards shared by every Solaroll repo |

## Other Solaroll repos

- [`solaroll-meter-gateway`](https://github.com/solaroll/solaroll-meter-gateway): the meter protocol, the gateway that carries signed usage to the chain and sends on/off commands, and a meter simulator (TypeScript)
- [`solaroll-operator-web`](https://github.com/solaroll/solaroll-operator-web): operator dashboard and the household top-up page (Next.js)

## Licence

[Apache-2.0](LICENSE).
