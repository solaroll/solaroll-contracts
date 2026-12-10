//! Constants, the usage-report message and the charge rule shared by the
//! Solaroll contracts.
//!
//! Every item here is part of the specification in `SPEC.md` ("Shared crate
//! `solaroll-types`"); change the specification first.
#![no_std]

use soroban_sdk::{contractclient, contracttype, Address, Bytes, BytesN, Env};

/// About one day of ledgers at Stellar's usual 5-second close time.
pub const DAY_IN_LEDGERS: u32 = 17_280;

/// Extend instance storage when fewer than this many ledgers of TTL remain.
pub const INSTANCE_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
/// Extend instance storage up to this many ledgers of TTL.
pub const INSTANCE_EXTEND_TO: u32 = 90 * DAY_IN_LEDGERS;

/// Extend a persistent entry when fewer than this many ledgers of TTL remain.
pub const PERSISTENT_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
/// Extend a persistent entry up to this many ledgers of TTL.
pub const PERSISTENT_EXTEND_TO: u32 = 90 * DAY_IN_LEDGERS;

/// Ledgers that must pass between proposing and executing an upgrade.
pub const UPGRADE_DELAY_LEDGERS: u32 = 2 * DAY_IN_LEDGERS;

// Each TTL window must extend past its own threshold, or every write would
// trigger another extension. Checked at compile time.
const _: () = assert!(INSTANCE_THRESHOLD < INSTANCE_EXTEND_TO);
const _: () = assert!(PERSISTENT_THRESHOLD < PERSISTENT_EXTEND_TO);

/// Shares in a revenue split must sum to this many basis points.
pub const BPS_DENOMINATOR: u32 = 10_000;
/// Most recipients in one split. Every loop over recipients is bounded by this.
pub const MAX_RECIPIENTS: u32 = 20;
/// Largest tariff accepted: 1,000 USDC per kWh at 7 decimals. Refuses typos.
pub const MAX_TARIFF: i128 = 10_000_000_000;

/// Length of the message a device signs for one usage report.
pub const USAGE_MESSAGE_LEN: u32 = 48;

/// An upgrade waiting for its delay to pass.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingUpgrade {
    pub wasm_hash: BytesN<32>,
    pub executable_at: u32,
}

/// The call the meter contract makes on the revenue contract after it has
/// transferred a charge there.
#[contractclient(name = "RevenueClient")]
pub trait RevenueInterface {
    fn receive(env: Env, meter_contract: Address, operator: Address, amount: i128);
}

/// The bytes a meter's device key signs: `meter_id`, then `wh` and
/// `report_seq` as 8-byte big-endian integers.
pub fn usage_message(env: &Env, meter_id: &BytesN<32>, wh: u64, report_seq: u64) -> Bytes {
    let mut message = Bytes::from_array(env, &meter_id.to_array());
    message.extend_from_array(&wh.to_be_bytes());
    message.extend_from_array(&report_seq.to_be_bytes());
    message
}

/// True when a tariff may be set on a meter.
pub fn valid_tariff(tariff_per_kwh: i128) -> bool {
    tariff_per_kwh > 0 && tariff_per_kwh <= MAX_TARIFF
}

/// The charge for `wh` watt-hours at `tariff_per_kwh`, rounded down and capped
/// at the remaining `credit`. Never negative. Cannot overflow: see `SPEC.md`.
pub fn charge_for(wh: u64, tariff_per_kwh: i128, credit: i128) -> i128 {
    let cost = i128::from(wh) * tariff_per_kwh / 1000;
    cost.min(credit).max(0)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn usage_message_is_id_then_big_endian_wh_and_sequence() {
        let env = Env::default();
        let id = BytesN::from_array(&env, &[7u8; 32]);
        let message = usage_message(&env, &id, 0x0102, 0x0A0B);

        assert_eq!(message.len(), USAGE_MESSAGE_LEN);
        assert_eq!(message.get(0), Some(7));
        assert_eq!(message.get(31), Some(7));
        assert_eq!(message.get(38), Some(0x01));
        assert_eq!(message.get(39), Some(0x02));
        assert_eq!(message.get(46), Some(0x0A));
        assert_eq!(message.get(47), Some(0x0B));
    }

    #[test]
    fn charge_is_watt_hours_times_tariff_per_kwh_rounded_down() {
        // 1.5 kWh at 0.2 USDC/kWh = 0.3 USDC.
        assert_eq!(charge_for(1_500, 2_000_000, i128::MAX), 3_000_000);
        // 1 Wh at 999 units/kWh rounds down to 0.
        assert_eq!(charge_for(1, 999, 100), 0);
    }

    #[test]
    fn charge_is_capped_at_credit_and_never_negative() {
        assert_eq!(charge_for(10_000, 2_000_000, 5_000_000), 5_000_000);
        assert_eq!(charge_for(10_000, 2_000_000, 0), 0);
        assert_eq!(charge_for(10_000, 2_000_000, -1), 0);
    }

    #[test]
    fn largest_inputs_do_not_overflow() {
        let charge = charge_for(u64::MAX, MAX_TARIFF, i128::MAX);
        assert_eq!(charge, i128::from(u64::MAX) * MAX_TARIFF / 1000);
    }

    #[test]
    fn tariff_must_be_positive_and_at_most_the_maximum() {
        assert!(valid_tariff(1));
        assert!(valid_tariff(MAX_TARIFF));
        assert!(!valid_tariff(0));
        assert!(!valid_tariff(-5));
        assert!(!valid_tariff(MAX_TARIFF + 1));
    }
}
