//! Meter: household credit, top-ups, and usage reports signed by each meter's
//! device key and carried by the gateway. Charges go to the revenue contract.
//!
//! See `SPEC.md`, section "`meter` contract".
#![no_std]

use solaroll_types::{INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD};
use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Token,
    Revenue,
    Gateway,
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
    BadSignature = 6,
    ReplayedReport = 7,
    NotOperator = 8,
    UpgradeNotProposed = 9,
    UpgradeDelayNotElapsed = 10,
}

#[contract]
pub struct Meter;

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

#[contractimpl]
impl Meter {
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
}

#[cfg(test)]
mod test;
