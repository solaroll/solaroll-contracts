# Threat model

What Solaroll protects, who could attack it, what we trust, and how each attack is prevented or limited. It covers this repo and `solaroll-meter-gateway`. Open problems link to Wave issues. Status: unaudited, testnet only.

## Assets

| Asset | Where it lives | Harm if lost or wrong |
| --- | --- | --- |
| Household credit | `meter` contract, per meter | a household pays for power it did not use, or loses prepaid money |
| Operator and investor revenue | `revenue` contract, claimable per recipient | income goes to the wrong party or is stuck |
| Power state of a home | the meter's relay, driven by commands the gateway signs | power cut without cause, or free power |
| Device keys | inside each meter | whoever holds one can report usage for that meter |
| Gateway key | the gateway's environment (`GATEWAY_SECRET`) | whoever holds it can submit reports and sign on/off commands |
| Admin key | the deployer's Stellar CLI key store | can change the gateway and upgrade both contracts |

## Actors

- **Household**: tops up and uses power. May try to use power without paying.
- **Operator**: registers meters, sets tariffs, receives revenue. May set unfair tariffs or try to cut power.
- **Investor**: receives a share of an operator's revenue.
- **Gateway operator**: runs the gateway. Trusted to relay; not trusted to invent usage.
- **Admin**: deploys and upgrades. Trusted, behind a time lock.
- **Outsider**: anyone on the internet who can reach the gateway or call the contracts.

## Trust assumptions

1. Device keys stay inside the meters. Usage is only as honest as the meter hardware.
2. The gateway relays reports and issues commands honestly, but the contract never takes its word for usage: every report must carry the device's signature.
3. The admin does not upgrade to malicious code. Upgrades wait `UPGRADE_DELAY_LEDGERS` (about 2 days), so anyone watching can react.
4. The token is a Stellar Asset Contract that behaves as documented.

## Attacks and how they are handled

| Attack | Prevented or limited by | Residual risk and issue |
| --- | --- | --- |
| Gateway invents or inflates usage | `report_usage` verifies the device's ed25519 signature over `meter_id, wh, report_seq`; a bad signature fails the whole call | none while device keys are safe |
| Gateway or outsider replays an old report | `report_seq` must be above `last_seq`; the gateway checks the same before queuing | replay across deployments with the same meter id: solaroll/solaroll-contracts#6, solaroll/solaroll-meter-gateway#3 |
| Device key stolen from a meter | the operator can only re-register under a new meter id today | key rotation that keeps credit: solaroll/solaroll-contracts#3 |
| Household charged more than its credit | `charge_for` caps every charge at remaining credit; credit never goes below zero | property test across random sequences: solaroll/solaroll-contracts#8 |
| Power cut without cause | the off command needs a `power_off` event (credit at zero) and then waits `OFF_GRACE_SECS`; a top-up cancels it; meters obey only commands signed by the gateway with a higher `command_seq` | emergency override for operators: solaroll/solaroll-meter-gateway#2 |
| Gateway down | meters keep their last relay state and never switch off on their own; reports queue on the meter and on the gateway's disk | gateway backoff and readiness: solaroll/solaroll-meter-gateway#7, solaroll/solaroll-meter-gateway#10 |
| Gateway flooded | request bodies are validated strictly | rate limiting is documented but not yet enforced: solaroll/solaroll-meter-gateway#1 |
| Tariff abuse by an operator | `valid_tariff` refuses zero, negative and above `MAX_TARIFF`; every change emits `tariff_changed` publicly | no cap on how often or how far a tariff moves, and no notice period; real deployments need a regulator's approval of tariffs |
| Revenue sent to the wrong party | only the linked meter contract can call `revenue.receive`; splits sum to exactly 10,000 basis points; remainders go to the operator | changing a split safely: solaroll/solaroll-contracts#2 |
| Household credit stuck when a meter is removed | not handled yet | refund on decommission: solaroll/solaroll-contracts#5 |
| Malicious upgrade | admin-only, after a public proposal and a 2-day delay | cancelling a bad proposal: solaroll/solaroll-contracts#7; successful upgrade path tested: solaroll/solaroll-contracts#9 |
| Personal data leaked on chain | only Stellar addresses, meter ids, keys and numbers are stored; no names, phones or locations | none |

## Open problems

- **Tariff fairness.** The contract limits tariffs only by `MAX_TARIFF`. A notice period before a higher tariff applies is a candidate for a future issue.
- **One gateway, one key.** The gateway key both submits reports and signs commands (`solaroll-meter-gateway` `docs/DECISIONS.md`). If it leaks, the admin replaces the gateway with `set_gateway`, and meters need the new public key installed.
- **Meter hardware.** Tamper resistance and certified metering are outside this code. Real deployments need certified meters.
