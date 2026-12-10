# Solaroll: product requirements

Copied from the Solaroll project plan on 2026-12-10. When this file and the code disagree about what the product should do, this file wins and the code is the bug; when this file is wrong, change it in its own pull request first.

## Summary

Households connected to a solar mini-grid or a home solar kit prepay for electricity in small amounts. A smart meter turns power on while the household has credit and off when it runs out. Payments settle on Stellar, so operators get paid instantly and investors in a mini-grid can see its revenue directly.

## Users and the problem

- **Household:** pays in cash to an agent, often runs out without warning, cannot top up remotely.
- **Mini-grid operator:** collects cash, reconciles by hand, and struggles to show revenue to investors.
- **Investor:** funds the mini-grid and receives a share of revenue.

## Scope

In v1: meters registered to an operator; tariff per kWh; household top-ups in USDC; signed usage reports from meters through a gateway; credit deducted per report; on/off command when credit crosses zero; revenue split between operator and investors.

Not in v1: real meter hardware integration beyond a documented gateway protocol and a simulator, mobile-money top-ups (link to an anchor), carbon credits.

## Milestones

| | Deliverable | Acceptance criteria |
| --- | --- | --- |
| M0 | Bootstrap | Three repos; CI green; SPEC.md and METER_PROTOCOL.md drafted. |
| M1 | Contracts | Tests for signed usage (valid, bad signature, replay), charges capped at credit, power_off event, revenue split sums exactly, claims; testnet deploy. |
| M2 | Gateway + simulator | Simulated meter goes on after top-up and off when credit runs out, on testnet, in a scripted test. |
| M3 | Operator web | Fleet view, top-up page and revenue claims working. |
| M4 | Wave-ready | 20+ issues; THREAT_MODEL.md (device key theft, gateway downtime, tariff abuse). |

## Risks and open questions

- Real deployments need certified meters and an energy regulator's approval of tariffs.
- Turning power off is a serious action. The off command needs a grace period and an emergency override documented with operators.
- Household identity stays off chain: a meter is linked to a household's Stellar address only, never a name, phone number or location.

## Repos

| Repo | What it is | Owner |
| --- | --- | --- |
| [`solaroll-contracts`](https://github.com/solaroll/solaroll-contracts) | Soroban smart contracts (Rust) | OTimileyin |
| [`solaroll-meter-gateway`](https://github.com/solaroll/solaroll-meter-gateway) | Meter protocol, gateway and simulator (TypeScript) | OTimileyin |
| [`solaroll-operator-web`](https://github.com/solaroll/solaroll-operator-web) | Operator dashboard and household top-up page (Next.js) | akinyemi07 |
