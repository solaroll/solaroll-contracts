//! Meter: household credit, top-ups, and usage reports signed by each meter's
//! device key and carried by the gateway. Charges go to the revenue contract.
//!
//! See `SPEC.md`, section "`meter` contract".
#![no_std]

use solaroll_types::{
    charge_for, usage_message, valid_tariff, PendingUpgrade, RevenueClient, INSTANCE_EXTEND_TO,
    INSTANCE_THRESHOLD, PERSISTENT_EXTEND_TO, PERSISTENT_THRESHOLD, UPGRADE_DELAY_LEDGERS,
};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    Address, BytesN, ContractExecutable, Env,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Token,
    Revenue,
    Gateway,
    PendingUpgrade,
    Meter(BytesN<32>),
}

/// One meter: who runs it, the key its device signs with, and its credit.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Meter {
    pub operator: Address,
    /// ed25519 public key of the device.
    pub device_key: BytesN<32>,
    pub household: Address,
    pub tariff_per_kwh: i128,
    pub credit: i128,
    /// 0 until the first report.
    pub last_seq: u64,
}

/// Errors of the meter contract. Codes are fixed: append, never renumber.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum MeterError {
    NotGateway = 1,
    MeterNotFound = 2,
    MeterExists = 3,
    InvalidTariff = 4,
    InvalidAmount = 5,
    /// Kept for clients: a bad signature traps in the host (see `SPEC.md`).
    BadSignature = 6,
    ReplayedReport = 7,
    NotOperator = 8,
    UpgradeNotProposed = 9,
    UpgradeDelayNotElapsed = 10,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GatewayChanged {
    pub gateway: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeterRegistered {
    #[topic]
    pub meter_id: BytesN<32>,
    #[topic]
    pub operator: Address,
    pub household: Address,
    pub tariff_per_kwh: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToppedUp {
    #[topic]
    pub meter_id: BytesN<32>,
    #[topic]
    pub payer: Address,
    pub amount: i128,
    pub credit: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Usage {
    #[topic]
    pub meter_id: BytesN<32>,
    pub wh: u64,
    pub charged: i128,
    pub credit: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PowerOff {
    #[topic]
    pub meter_id: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TariffChanged {
    #[topic]
    pub meter_id: BytesN<32>,
    pub tariff: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminChanged {
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeProposed {
    pub wasm_hash: BytesN<32>,
    pub executable_at: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Upgraded {
    pub wasm_hash: BytesN<32>,
}

#[contract]
pub struct MeterContract;

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

fn get(env: &Env, key: &DataKey) -> Address {
    env.storage()
        .instance()
        .get(key)
        .expect("set by the constructor")
}

fn load_meter(env: &Env, meter_id: &BytesN<32>) -> Meter {
    let key = DataKey::Meter(meter_id.clone());
    match env.storage().persistent().get(&key) {
        Some(meter) => {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
            meter
        }
        None => panic_with_error!(env, MeterError::MeterNotFound),
    }
}

fn save_meter(env: &Env, meter_id: &BytesN<32>, meter: &Meter) {
    let key = DataKey::Meter(meter_id.clone());
    env.storage().persistent().set(&key, meter);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
}

fn require_tariff(env: &Env, tariff: i128) {
    if !valid_tariff(tariff) {
        panic_with_error!(env, MeterError::InvalidTariff);
    }
}

#[contractimpl]
impl MeterContract {
    pub fn __constructor(
        env: Env,
        admin: Address,
        token: Address,
        revenue: Address,
        gateway: Address,
    ) {
        let instance = env.storage().instance();
        instance.set(&DataKey::Admin, &admin);
        instance.set(&DataKey::Token, &token);
        instance.set(&DataKey::Revenue, &revenue);
        instance.set(&DataKey::Gateway, &gateway);
        bump_instance(&env);
    }

    pub fn admin(env: Env) -> Address {
        get(&env, &DataKey::Admin)
    }

    /// The token households top up in.
    pub fn token(env: Env) -> Address {
        get(&env, &DataKey::Token)
    }

    /// The revenue contract every charge is sent to.
    pub fn revenue(env: Env) -> Address {
        get(&env, &DataKey::Revenue)
    }

    /// The only address allowed to submit usage reports.
    pub fn gateway(env: Env) -> Address {
        get(&env, &DataKey::Gateway)
    }

    /// Replaces the gateway, for example after rotating its key.
    pub fn set_gateway(env: Env, gateway: Address) {
        get(&env, &DataKey::Admin).require_auth();
        env.storage().instance().set(&DataKey::Gateway, &gateway);
        bump_instance(&env);
        GatewayChanged { gateway }.publish(&env);
    }

    /// Adds a meter with zero credit, so it stays off until its first top-up.
    pub fn register_meter(
        env: Env,
        operator: Address,
        meter_id: BytesN<32>,
        device_key: BytesN<32>,
        household: Address,
        tariff_per_kwh: i128,
    ) {
        operator.require_auth();
        if env
            .storage()
            .persistent()
            .has(&DataKey::Meter(meter_id.clone()))
        {
            panic_with_error!(&env, MeterError::MeterExists);
        }
        require_tariff(&env, tariff_per_kwh);
        save_meter(
            &env,
            &meter_id,
            &Meter {
                operator: operator.clone(),
                device_key,
                household: household.clone(),
                tariff_per_kwh,
                credit: 0,
                last_seq: 0,
            },
        );
        bump_instance(&env);
        MeterRegistered {
            meter_id,
            operator,
            household,
            tariff_per_kwh,
        }
        .publish(&env);
    }

    /// Moves `amount` from `payer` into `meter_id`'s credit. Anyone may pay.
    pub fn top_up(env: Env, payer: Address, meter_id: BytesN<32>, amount: i128) {
        payer.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, MeterError::InvalidAmount);
        }
        let mut meter = load_meter(&env, &meter_id);
        token::TokenClient::new(&env, &get(&env, &DataKey::Token)).transfer(
            &payer,
            &env.current_contract_address(),
            &amount,
        );
        meter.credit += amount;
        save_meter(&env, &meter_id, &meter);
        bump_instance(&env);
        ToppedUp {
            meter_id,
            payer,
            amount,
            credit: meter.credit,
        }
        .publish(&env);
    }

    /// Charges a usage report signed by the meter's device and sends the
    /// charge to the revenue contract. Emits `power_off` when credit runs out.
    pub fn report_usage(
        env: Env,
        gateway: Address,
        meter_id: BytesN<32>,
        wh: u64,
        report_seq: u64,
        signature: BytesN<64>,
    ) {
        if gateway != get(&env, &DataKey::Gateway) {
            panic_with_error!(&env, MeterError::NotGateway);
        }
        gateway.require_auth();
        let mut meter = load_meter(&env, &meter_id);
        if report_seq <= meter.last_seq {
            panic_with_error!(&env, MeterError::ReplayedReport);
        }
        // Traps on a bad signature: nothing below runs and nothing changes.
        env.crypto().ed25519_verify(
            &meter.device_key,
            &usage_message(&env, &meter_id, wh, report_seq),
            &signature,
        );

        let before = meter.credit;
        let charged = charge_for(wh, meter.tariff_per_kwh, before);
        meter.credit = before - charged;
        meter.last_seq = report_seq;
        save_meter(&env, &meter_id, &meter);

        if charged > 0 {
            let revenue = get(&env, &DataKey::Revenue);
            let this = env.current_contract_address();
            token::TokenClient::new(&env, &get(&env, &DataKey::Token))
                .transfer(&this, &revenue, &charged);
            RevenueClient::new(&env, &revenue).receive(&this, &meter.operator, &charged);
        }
        bump_instance(&env);
        Usage {
            meter_id: meter_id.clone(),
            wh,
            charged,
            credit: meter.credit,
        }
        .publish(&env);
        if before > 0 && meter.credit == 0 {
            PowerOff { meter_id }.publish(&env);
        }
    }

    /// Changes a meter's tariff; only its operator may.
    pub fn set_tariff(env: Env, operator: Address, meter_id: BytesN<32>, tariff: i128) {
        operator.require_auth();
        let mut meter = load_meter(&env, &meter_id);
        if meter.operator != operator {
            panic_with_error!(&env, MeterError::NotOperator);
        }
        require_tariff(&env, tariff);
        meter.tariff_per_kwh = tariff;
        save_meter(&env, &meter_id, &meter);
        bump_instance(&env);
        TariffChanged { meter_id, tariff }.publish(&env);
    }

    /// The meter's remaining credit.
    pub fn credit(env: Env, meter_id: BytesN<32>) -> i128 {
        load_meter(&env, &meter_id).credit
    }

    pub fn get_meter(env: Env, meter_id: BytesN<32>) -> Meter {
        load_meter(&env, &meter_id)
    }

    /// Hands the admin role to `new_admin`; both must sign.
    pub fn set_admin(env: Env, new_admin: Address) {
        get(&env, &DataKey::Admin).require_auth();
        new_admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &new_admin);
        bump_instance(&env);
        AdminChanged { new_admin }.publish(&env);
    }

    /// Proposes installing `wasm_hash` after `UPGRADE_DELAY_LEDGERS`. A new
    /// proposal replaces a pending one and restarts the delay.
    pub fn propose_upgrade(env: Env, wasm_hash: BytesN<32>) {
        get(&env, &DataKey::Admin).require_auth();
        let executable_at = env
            .ledger()
            .sequence()
            .saturating_add(UPGRADE_DELAY_LEDGERS);
        env.storage().instance().set(
            &DataKey::PendingUpgrade,
            &PendingUpgrade {
                wasm_hash: wasm_hash.clone(),
                executable_at,
            },
        );
        bump_instance(&env);
        UpgradeProposed {
            wasm_hash,
            executable_at,
        }
        .publish(&env);
    }

    /// Installs the pending upgrade once its delay has passed.
    pub fn execute_upgrade(env: Env) {
        get(&env, &DataKey::Admin).require_auth();
        let pending: PendingUpgrade = match env.storage().instance().get(&DataKey::PendingUpgrade) {
            Some(pending) => pending,
            None => panic_with_error!(&env, MeterError::UpgradeNotProposed),
        };
        if env.ledger().sequence() < pending.executable_at {
            panic_with_error!(&env, MeterError::UpgradeDelayNotElapsed);
        }
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        bump_instance(&env);
        Upgraded {
            wasm_hash: pending.wasm_hash.clone(),
        }
        .publish(&env);
        env.deployer()
            .update_current_contract(ContractExecutable::Wasm(pending.wasm_hash));
    }
}

#[cfg(test)]
mod test;
