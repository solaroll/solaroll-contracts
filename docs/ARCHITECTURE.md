# Architecture: solaroll-contracts

How this repo fits into Solaroll and how it is built inside. Update it in the same pull request as any change that adds a component, a dependency between repos, or a trust boundary.

## The project as a whole

```mermaid
flowchart LR
  Household -->|top_up| Meter[meter contract]
  Sim[Meter simulator / device] -->|signed usage| Gateway[meter-gateway]
  Gateway -->|report_usage| Meter
  Meter -->|credit change events| Gateway
  Gateway -->|on/off command| Sim
  Meter -->|revenue| Split[revenue contract]
  Split --> Operator
  Split --> Investors
  Web[operator-web] --> Meter
  Web --> Split
```

| Repo | What it is |
| --- | --- |
| [`solaroll-contracts`](https://github.com/solaroll/solaroll-contracts) | Soroban smart contracts (Rust) |
| [`solaroll-meter-gateway`](https://github.com/solaroll/solaroll-meter-gateway) | Meter protocol, gateway and simulator (TypeScript) |
| [`solaroll-operator-web`](https://github.com/solaroll/solaroll-operator-web) | Operator dashboard and household top-up page (Next.js) |

This repo: **solaroll-contracts** (Soroban smart contracts, Rust).

## Inside this repo

| Component | Path | Responsibility |
| --- | --- | --- |
| `solaroll-types` | `crates/types` | TTL and upgrade constants, limits (basis points, recipients, tariff), the usage-report message layout and `charge_for`, the one place a charge is computed |
| `meter` | `contracts/meter` | Meters registered to operators, household credit, top-ups, signed usage reports from the registered gateway, charges capped at credit, `power_off`, forwarding each charge to `revenue` |
| `revenue` | `contracts/revenue` | Each operator's revenue split, revenue received from the meter contract, and claims by each recipient |

## Data flow

1. The operator registers a meter with its device public key, the household's address and a tariff (`meter.register_meter`).
2. The household tops up in USDC (`meter.top_up`); the tokens move into the meter contract and the meter's credit grows.
3. The device signs `meter_id || wh || report_seq`; the gateway submits it (`meter.report_usage`).
4. The meter contract checks the gateway, the signature and the sequence, charges `wh * tariff / 1000` capped at credit, and moves the charge to `revenue` (`revenue.receive`).
5. When credit reaches zero the contract emits `power_off`; the gateway sends the off command. A later top-up emits `topped_up` and the gateway turns the meter back on.
6. Operator and investors claim their share from `revenue` (`revenue.claim`).

## Trust boundaries

| Boundary | What crosses it | How it is checked |
| --- | --- | --- |
| Household or operator wallet to contract | signed invocation | `require_auth` on the acting address |
| Device to gateway to `meter` | usage report | ed25519 signature by the meter's registered device key, verified on chain; `report_seq` must increase, so the gateway cannot invent, change or replay usage |
| Gateway to `meter` | `report_usage` | `require_auth` on the gateway address set by the admin |
| `meter` to `revenue` | `receive` | `require_auth` on the meter contract address stored once in `revenue` |
| Contract to token | top-ups, revenue and claims | the Stellar Asset Contract checks authorization; both contracts track every amount internally |
| Admin to contracts | gateway address, upgrades | admin auth; upgrades wait `UPGRADE_DELAY_LEDGERS` after being proposed, in public events |

## State

| Where | What is stored | Who can change it |
| --- | --- | --- |
| `meter` instance | admin, token, revenue contract, gateway | admin |
| `meter` persistent | per meter: operator, device key, household, tariff, credit, last report sequence | operator (tariff), household and payers (credit up), gateway reports (credit down, sequence) |
| `revenue` instance | admin, token, meter contract | admin (once) |
| `revenue` persistent | per operator: split; per (recipient, operator): claimable | operator (split), meter contract (revenue in), recipient (claim) |

## External dependencies

| Dependency | Used for | What happens if it is down |
| --- | --- | --- |
| Stellar RPC (testnet) | reads, simulation, submission | gateway buffers usage reports and resubmits in order; households cannot top up until it returns |

## Deployment

Testnet only until the mainnet milestone. Contract ids are recorded in `deployments/testnet.json`.
