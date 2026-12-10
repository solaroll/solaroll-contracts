# 05. Pay-as-you-go solar

Working name: **Solaroll**. Repos: `solaroll-contracts`, `solaroll-meter-gateway`, `solaroll-operator-web`.

## Summary

Households connected to a solar mini-grid or a home solar kit prepay for electricity in small amounts. A smart meter turns power on while the household has credit and off when it runs out. Payments settle on Stellar, so operators get paid instantly and investors in a mini-grid can see its revenue directly.

## Users and the problem

- **Household:** pays in cash to an agent, often runs out without warning, cannot top up remotely.
- **Mini-grid operator:** collects cash, reconciles by hand, and struggles to show revenue to investors.
- **Investor:** funds the mini-grid and receives a share of revenue.

## Scope

In v1: meters registered to an operator; tariff per kWh; household top-ups in USDC; signed usage reports from meters through a gateway; credit deducted per report; on/off command when credit crosses zero; revenue split between operator and investors.

Not in v1: real meter hardware integration beyond a documented gateway protocol and a simulator, mobile-money top-ups (link to an anchor), carbon credits.

## Architecture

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

## Contracts (`solaroll-contracts`)

### `meter`

| Function | Auth | Errors | Event |
| --- | --- | --- | --- |
| `register_meter(operator, meter_id: BytesN<32>, device_key: BytesN<32>, household: Address, tariff_per_kwh: i128)` | operator | `MeterExists`, `InvalidTariff` | `meter_registered {meter_id, operator} household, tariff_per_kwh` |
| `top_up(payer, meter_id, amount)` | payer | `MeterNotFound`, `InvalidAmount` | `topped_up {meter_id, payer} amount, credit` |
| `report_usage(gateway, meter_id, wh: u64, report_seq: u64, signature: BytesN<64>)` | registered gateway | `NotGateway`, `MeterNotFound`, `BadSignature`, `ReplayedReport` | `usage {meter_id} wh, charged, credit` and `power_off {meter_id}` when credit reaches 0 |
| `set_tariff(operator, meter_id, tariff)` | operator | `NotOperator`, `InvalidTariff` | `tariff_changed {meter_id} tariff` |
| `credit(meter_id)`, `get_meter(meter_id)` | view | | |

The usage report is signed by the meter's device key (ed25519, verified with `env.crypto().ed25519_verify`) over `meter_id || wh || report_seq`, and `report_seq` must increase, so a gateway cannot invent or replay usage. Charges: `wh * tariff_per_kwh / 1000`, capped at the remaining credit. Each charge is forwarded to the `revenue` contract.

### `revenue`

| Function | Auth | Errors | Event |
| --- | --- | --- | --- |
| `configure(operator, shares: Vec<(Address, u32)>)` | operator | `SharesNotFull` (must sum to 10,000 bps), `TooManyRecipients` (max 20) | `split_configured {operator}` |
| `receive(meter_contract, operator, amount)` | meter contract | `NotMeterContract` | `revenue_received {operator} amount` |
| `claim(recipient, operator)` | recipient | `NothingToClaim` | `claimed {recipient, operator} amount` |
| `claimable(recipient, operator)` | view | | |

## Off-chain: `solaroll-meter-gateway`

- Speaks a small documented protocol to meters (MQTT or HTTPS, JSON messages with device signatures), defined in `docs/METER_PROTOCOL.md`.
- Batches and submits usage reports; listens for `power_off` and `topped_up` events and sends on/off commands.
- Ships a meter simulator (`npm run simulate`) that produces realistic household load curves, so everything is testable without hardware.

## Front end: `solaroll-operator-web`

Screens: meter fleet with credit and status; meter detail with usage chart; tariff management; revenue split and claims; household top-up page reachable by a SEP-7 link or QR code printed on the meter.

## Milestones

| | Deliverable | Acceptance criteria |
| --- | --- | --- |
| M0 | Bootstrap | Three repos; CI green; SPEC.md and METER_PROTOCOL.md drafted. |
| M1 | Contracts | Tests for signed usage (valid, bad signature, replay), charges capped at credit, power_off event, revenue split sums exactly, claims; testnet deploy. |
| M2 | Gateway + simulator | Simulated meter goes on after top-up and off when credit runs out, on testnet, in a scripted test. |
| M3 | Operator web | Fleet view, top-up page and revenue claims working. |
| M4 | Wave-ready | 20+ issues; THREAT_MODEL.md (device key theft, gateway downtime, tariff abuse). |

## Starter issues (after M1)

1. `meter`: low-credit event when credit falls below one day's average use (150).
2. `revenue`: operator can update shares only for future revenue (150).
3. Gateway: offline buffering of usage reports with ordered resubmission (200).
4. Simulator: configurable household profiles (100).
5. Operator web: usage chart per meter (150).
6. Operator web: printable QR top-up label per meter (100).
7. Docs: meter protocol examples for hardware makers (100).

## Risks and open questions

- Real deployments need certified meters and an energy regulator's approval of tariffs.
- Turning power off is a serious action. The off command needs a grace period and an emergency override documented with operators.

## Kickoff prompt

```text
You are building Solaroll, project 05 in the wave-blueprints folder.
Read, in order: wave-blueprints/AGENTS.md, wave-blueprints/projects/05-payg-solar.md,
wave-blueprints/docs/02-architecture-standards.md, wave-blueprints/docs/03-quality-and-ci.md,
and wave-blueprints/docs/04-repo-bootstrap.md.
Build milestone <M0|M1|...> only, in the repo <solaroll-contracts|solaroll-meter-gateway|solaroll-operator-web>.
Follow the contract specification in the project file exactly; write SPEC.md first, then code, then tests.
Run every local check from 03-quality-and-ci.md before opening one pull request for the milestone.
Stop when the milestone's acceptance criteria are met and report what you verified.
```
