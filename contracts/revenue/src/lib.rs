//! Revenue: each operator's split between the operator and its investors, the
//! revenue the meter contract sends in, and each recipient's claims.
//!
//! See `SPEC.md`, section "`revenue` contract".
#![no_std]

use solaroll_types::{INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD};
use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Token,
    MeterContract,
}

/// Errors of the revenue contract. Codes are fixed: append, never renumber.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RevenueError {
    SharesNotFull = 1,
    TooManyRecipients = 2,
    NotMeterContract = 3,
    NothingToClaim = 4,
    MeterContractAlreadySet = 5,
    MeterContractNotSet = 6,
    AlreadyConfigured = 7,
    InvalidShare = 8,
    InvalidAmount = 9,
    UpgradeNotProposed = 10,
    UpgradeDelayNotElapsed = 11,
}

#[contract]
pub struct Revenue;

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

#[contractimpl]
impl Revenue {
    /// Creates the contract. The meter contract is set once afterwards with
    /// `set_meter_contract` (M1), because the meter needs this address first.
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        bump_instance(&env);
    }

    pub fn admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("set by the constructor")
    }

    /// The token revenue is paid and claimed in.
    pub fn token(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&DataKey::Token)
            .expect("set by the constructor")
    }

    /// The meter contract allowed to send revenue, once it is set.
    pub fn meter_contract(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::MeterContract)
    }
}

#[cfg(test)]
mod test;
