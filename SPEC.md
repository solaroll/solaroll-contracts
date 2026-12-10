# solaroll-contracts specification

The public surface of this repo. Change this file first, in its own commit, then the code, then the tests. Never renumber an error code or change an event's fields after a version is tagged; append instead.

The **M** column says which milestone implements each function. Everything in this file is the agreed design; anything not yet implemented is marked with its milestone.

## What this design guarantees

1. **Only the meter decides usage.** A usage report counts only if the meter's own device key signed it. The gateway carries reports but cannot invent, change or replay them: each report has a sequence number that must increase.
2. **A household never pays more than its credit.** A charge is capped at the meter's remaining credit; credit never goes below zero.
3. **Power goes off only when credit runs out.** `power_off` is emitted exactly when a report takes a meter's credit to zero, and at no other time.
4. **Revenue splits add up exactly.** Every unit charged lands with a recipient; rounding remainders go to the operator. Nothing stays in the contracts unaccounted for.
5. **Nothing personal is on chain.** A meter is linked to a household's Stellar address only, never a name, phone number or location.

## Build and versions

| Item | Version |
| --- | --- |
| Rust | 1.100.0, pinned in `rust-toolchain.toml` |
| soroban-sdk | 29.0.1 (workspace dependency) |
| Target | `wasm32v1-none` |
| Stellar CLI | 28.1.0 (`stellar contract build`) |

## Units

| Quantity | Type | Unit |
| --- | --- | --- |
| Token amounts, credit, tariffs | `i128` | the asset's smallest unit (7 decimals for Stellar assets: 1 USDC = 10,000,000) |
| Energy | `u64` | watt-hours (Wh) |
| Tariff | `i128` | token units per kilowatt-hour |
| Shares | `u32` | basis points; 10,000 = 100% |
| Report sequence | `u64` | per meter, strictly increasing, gaps allowed |
| Upgrade delay | `u32` | ledgers, from `env.ledger().sequence()` |

## Shared crate `solaroll-types`

| Item | Value or shape | Purpose |
| --- | --- | --- |
| `DAY_IN_LEDGERS` | 17,280 | about one day at 5-second ledgers |
| `INSTANCE_THRESHOLD` / `INSTANCE_EXTEND_TO` | 30 / 90 days in ledgers | instance storage TTL |
| `PERSISTENT_THRESHOLD` / `PERSISTENT_EXTEND_TO` | 30 / 90 days in ledgers | persistent entry TTL, extended on every read or write of the entry |
| `UPGRADE_DELAY_LEDGERS` | 2 days in ledgers | wait between proposing and executing an upgrade |
| `BPS_DENOMINATOR` | 10,000 | shares must sum to this |
| `MAX_RECIPIENTS` | 20 | most recipients in a split; bounds every loop |
| `MAX_TARIFF` | 10,000,000,000 (1,000 USDC per kWh) | largest tariff accepted; refuses obvious typos |
| `usage_message(meter_id, wh, report_seq) -> Bytes` | 48 bytes | what the device signs: `meter_id` (32 bytes) then `wh` and `report_seq`, each 8 bytes big-endian |
| `charge_for(wh, tariff_per_kwh, credit) -> i128` | `min(wh * tariff_per_kwh / 1000, credit)`, rounded down | the one place a charge is computed |
| `valid_tariff(tariff) -> bool` | `0 < tariff <= MAX_TARIFF` | the one place a tariff is checked |
| `RevenueInterface` / `RevenueClient` | `receive(meter_contract, operator, amount)` | the one call `meter` makes on `revenue` |

`wh * tariff_per_kwh` is computed in `i128`: the largest product, `u64::MAX * MAX_TARIFF`, is about 1.8 × 10^29, far below `i128::MAX` (1.7 × 10^38), so it cannot overflow.

## Functions both contracts share

| Function | Auth | M | Behaviour |
| --- | --- | --- | --- |
| `admin() -> Address` | view | M0 | current admin |
| `set_admin(new_admin)` | admin and new admin | M1 | event `admin_changed {} new_admin` |
| `propose_upgrade(wasm_hash)` | admin | M1 | stores the hash and the ledger it becomes executable; event `upgrade_proposed {} wasm_hash, executable_at` |
| `execute_upgrade()` | admin | M1 | errors `UpgradeNotProposed`, `UpgradeDelayNotElapsed`; event `upgraded {} wasm_hash` |

## `meter` contract: credit and usage

### Storage

| Key | Storage | Value |
| --- | --- | --- |
| `Admin` | instance | `Address` |
| `Token` | instance | `Address`, the Stellar Asset Contract households pay in |
| `Revenue` | instance | `Address` of the `revenue` contract |
| `Gateway` | instance | `Address` allowed to submit usage reports |
| `PendingUpgrade` | instance | `PendingUpgrade` |
| `Meter(BytesN<32>)` | persistent | `Meter` |

```text
Meter {
    operator: Address,
    device_key: BytesN<32>,   // ed25519 public key of the device
    household: Address,
    tariff_per_kwh: i128,
    credit: i128,
    last_seq: u64,            // 0 until the first report
}
```

### Functions

| Function | Auth | M | Errors | Event |
| --- | --- | --- | --- | --- |
| `__constructor(admin, token, revenue, gateway)` | | M0 | | |
| `token()`, `revenue()`, `gateway()` | view | M0 | | |
| `set_gateway(gateway)` | admin | M1 | | `gateway_changed {} gateway` |
| `register_meter(operator, meter_id: BytesN<32>, device_key: BytesN<32>, household: Address, tariff_per_kwh: i128)` | operator | M1 | `MeterExists`, `InvalidTariff` | `meter_registered {meter_id, operator} household, tariff_per_kwh` |
| `top_up(payer, meter_id, amount: i128)` | payer | M1 | `MeterNotFound`, `InvalidAmount` | `topped_up {meter_id, payer} amount, credit` |
| `report_usage(gateway, meter_id, wh: u64, report_seq: u64, signature: BytesN<64>)` | gateway | M1 | `NotGateway`, `MeterNotFound`, `BadSignature`, `ReplayedReport` | `usage {meter_id} wh, charged, credit`, then `power_off {meter_id}` when credit reaches 0 |
| `set_tariff(operator, meter_id, tariff: i128)` | operator | M1 | `MeterNotFound`, `NotOperator`, `InvalidTariff` | `tariff_changed {meter_id} tariff` |
| `credit(meter_id) -> i128` | view | M1 | `MeterNotFound` | |
| `get_meter(meter_id) -> Meter` | view | M1 | `MeterNotFound` | |

Rules:

- `top_up` moves `amount` from `payer` to this contract and adds it to the meter's credit. Anyone may top up any meter.
- `report_usage` checks, in this order: the caller is the stored gateway (`NotGateway`); the meter exists (`MeterNotFound`); `report_seq > last_seq` (`ReplayedReport`); the signature verifies with `env.crypto().ed25519_verify(device_key, usage_message(...), signature)`. The host traps on a bad signature, so a bad signature fails the whole invocation with a host crypto error and nothing changes. `BadSignature` keeps its code so clients and the gateway can name the failure; the contract cannot return it itself.
- The charge is `charge_for(wh, tariff, credit)`. It is subtracted from credit, transferred to the `revenue` contract and reported with `revenue.receive(this contract, operator, charge)`. A zero charge transfers nothing and skips `receive`.
- `power_off` is emitted only when credit was above zero before the report and is zero after it.
- `register_meter` starts the meter with zero credit, so a new meter is off until its first top-up.

### Errors (`MeterError`)

| Code | Name |
| --- | --- |
| 1 | `NotGateway` |
| 2 | `MeterNotFound` |
| 3 | `MeterExists` |
| 4 | `InvalidTariff` |
| 5 | `InvalidAmount` |
| 6 | `BadSignature` |
| 7 | `ReplayedReport` |
| 8 | `NotOperator` |
| 9 | `UpgradeNotProposed` |
| 10 | `UpgradeDelayNotElapsed` |

## `revenue` contract: splits and claims

### Storage

| Key | Storage | Value |
| --- | --- | --- |
| `Admin` | instance | `Address` |
| `Token` | instance | `Address` |
| `MeterContract` | instance | `Address`, set once |
| `PendingUpgrade` | instance | `PendingUpgrade` |
| `Split(Address)` | persistent | `Vec<(Address, u32)>` for an operator |
| `Claimable(Address, Address)` | persistent | `i128` for (recipient, operator) |

### Functions

| Function | Auth | M | Errors | Event |
| --- | --- | --- | --- | --- |
| `__constructor(admin, token)` | | M0 | | |
| `token()`, `meter_contract() -> Option<Address>` | view | M0 | | |
| `set_meter_contract(meter_contract)` | admin | M1 | `MeterContractAlreadySet` | `meter_contract_set {} meter_contract` |
| `configure(operator, shares: Vec<(Address, u32)>)` | operator | M1 | `SharesNotFull`, `TooManyRecipients`, `InvalidShare`, `AlreadyConfigured` | `split_configured {operator} shares` |
| `receive(meter_contract, operator, amount: i128)` | meter contract | M1 | `MeterContractNotSet`, `NotMeterContract`, `InvalidAmount` | `revenue_received {operator} amount` |
| `claim(recipient, operator) -> i128` | recipient | M1 | `NothingToClaim` | `claimed {recipient, operator} amount` |
| `split(operator) -> Vec<(Address, u32)>` | view | M1 | | |
| `claimable(recipient, operator) -> i128` | view | M1 | | |

Rules:

- `configure` is accepted once per operator in v1. Shares must be 1 to `MAX_RECIPIENTS` entries, each above zero, no recipient twice (`InvalidShare`), summing to exactly `BPS_DENOMINATOR` (`SharesNotFull`). Changing a split later is a starter issue: it must apply to future revenue only.
- An operator with no split receives all of its revenue.
- `receive` credits each recipient `amount * bps / 10000`, rounded down; the remainder is credited to the operator, so the credited amounts always sum to `amount`. The meter contract has already transferred `amount` to this contract.
- `claim` transfers the whole claimable amount to the recipient and sets it to zero.

### Errors (`RevenueError`)

| Code | Name |
| --- | --- |
| 1 | `SharesNotFull` |
| 2 | `TooManyRecipients` |
| 3 | `NotMeterContract` |
| 4 | `NothingToClaim` |
| 5 | `MeterContractAlreadySet` |
| 6 | `MeterContractNotSet` |
| 7 | `AlreadyConfigured` |
| 8 | `InvalidShare` |
| 9 | `InvalidAmount` |
| 10 | `UpgradeNotProposed` |
| 11 | `UpgradeDelayNotElapsed` |

## Conservation

At every point: the `meter` contract's token balance equals the sum of all meters' credit, and the `revenue` contract's token balance equals the sum of everything claimable. M1 tests check both after every step of a full scenario.

## Deployment order

1. Deploy `revenue(admin, token)`.
2. Deploy `meter(admin, token, revenue, gateway)`.
3. `revenue.set_meter_contract(meter)`.
4. Record both ids in `deployments/testnet.json`.

## Open questions

- The signed message has no network or contract id in it, so a report signed for one deployment could be replayed against a fresh deployment of the same meter id. Operators re-register meters with new device keys on a new deployment; adding a domain separator is a candidate for M4.
