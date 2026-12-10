//! Revenue: each operator's split between the operator and its investors, the
//! revenue the meter contract sends in, and each recipient's claims.
//!
//! See `SPEC.md`, section "`revenue` contract".
#![no_std]

use solaroll_types::{
    PendingUpgrade, BPS_DENOMINATOR, INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD, MAX_RECIPIENTS,
    PERSISTENT_EXTEND_TO, PERSISTENT_THRESHOLD, UPGRADE_DELAY_LEDGERS,
};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    vec, Address, BytesN, ContractExecutable, Env, Vec,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Token,
    MeterContract,
    PendingUpgrade,
    Split(Address),
    Claimable(Address, Address),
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

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeterContractSet {
    pub meter_contract: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SplitConfigured {
    #[topic]
    pub operator: Address,
    pub shares: Vec<(Address, u32)>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueReceived {
    #[topic]
    pub operator: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claimed {
    #[topic]
    pub recipient: Address,
    #[topic]
    pub operator: Address,
    pub amount: i128,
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
pub struct Revenue;

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

fn get_address(env: &Env, key: &DataKey) -> Address {
    env.storage()
        .instance()
        .get(key)
        .expect("set by the constructor")
}

fn read_persistent<V: soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>(
    env: &Env,
    key: &DataKey,
) -> Option<V> {
    let value = env.storage().persistent().get(key);
    if value.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
    }
    value
}

fn write_claimable(env: &Env, recipient: &Address, operator: &Address, amount: i128) {
    let key = DataKey::Claimable(recipient.clone(), operator.clone());
    if amount == 0 {
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, &amount);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
    }
}

fn claimable_of(env: &Env, recipient: &Address, operator: &Address) -> i128 {
    read_persistent(
        env,
        &DataKey::Claimable(recipient.clone(), operator.clone()),
    )
    .unwrap_or(0)
}

fn add_claimable(env: &Env, recipient: &Address, operator: &Address, amount: i128) {
    if amount > 0 {
        let total = claimable_of(env, recipient, operator) + amount;
        write_claimable(env, recipient, operator, total);
    }
}

fn split_of(env: &Env, operator: &Address) -> Vec<(Address, u32)> {
    read_persistent(env, &DataKey::Split(operator.clone()))
        .unwrap_or_else(|| vec![env, (operator.clone(), BPS_DENOMINATOR)])
}

#[contractimpl]
impl Revenue {
    /// Creates the contract. The meter contract is set once afterwards with
    /// `set_meter_contract`, because the meter needs this address first.
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        bump_instance(&env);
    }

    pub fn admin(env: Env) -> Address {
        get_address(&env, &DataKey::Admin)
    }

    /// The token revenue is paid and claimed in.
    pub fn token(env: Env) -> Address {
        get_address(&env, &DataKey::Token)
    }

    /// The meter contract allowed to send revenue, once it is set.
    pub fn meter_contract(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::MeterContract)
    }

    /// Links the meter contract, the only caller of `receive`. Set once.
    pub fn set_meter_contract(env: Env, meter_contract: Address) {
        get_address(&env, &DataKey::Admin).require_auth();
        if env.storage().instance().has(&DataKey::MeterContract) {
            panic_with_error!(&env, RevenueError::MeterContractAlreadySet);
        }
        env.storage()
            .instance()
            .set(&DataKey::MeterContract, &meter_contract);
        bump_instance(&env);
        MeterContractSet { meter_contract }.publish(&env);
    }

    /// Sets how `operator`'s revenue is shared. Accepted once per operator.
    pub fn configure(env: Env, operator: Address, shares: Vec<(Address, u32)>) {
        operator.require_auth();
        let key = DataKey::Split(operator.clone());
        if env.storage().persistent().has(&key) {
            panic_with_error!(&env, RevenueError::AlreadyConfigured);
        }
        if shares.len() > MAX_RECIPIENTS {
            panic_with_error!(&env, RevenueError::TooManyRecipients);
        }
        if shares.is_empty() {
            panic_with_error!(&env, RevenueError::SharesNotFull);
        }
        let mut total: u32 = 0;
        for (i, (recipient, bps)) in shares.iter().enumerate() {
            if bps == 0 || bps > BPS_DENOMINATOR {
                panic_with_error!(&env, RevenueError::InvalidShare);
            }
            for (other, _) in shares.iter().skip(i + 1) {
                if other == recipient {
                    panic_with_error!(&env, RevenueError::InvalidShare);
                }
            }
            total += bps;
        }
        if total != BPS_DENOMINATOR {
            panic_with_error!(&env, RevenueError::SharesNotFull);
        }
        env.storage().persistent().set(&key, &shares);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
        SplitConfigured { operator, shares }.publish(&env);
    }

    /// Credits `amount`, already transferred here by the meter contract, to
    /// `operator`'s recipients. Rounding remainders go to the operator.
    pub fn receive(env: Env, meter_contract: Address, operator: Address, amount: i128) {
        let expected: Address = match env.storage().instance().get(&DataKey::MeterContract) {
            Some(expected) => expected,
            None => panic_with_error!(&env, RevenueError::MeterContractNotSet),
        };
        if meter_contract != expected {
            panic_with_error!(&env, RevenueError::NotMeterContract);
        }
        meter_contract.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, RevenueError::InvalidAmount);
        }
        let mut credited: i128 = 0;
        for (recipient, bps) in split_of(&env, &operator).iter() {
            let part = amount * i128::from(bps) / i128::from(BPS_DENOMINATOR);
            add_claimable(&env, &recipient, &operator, part);
            credited += part;
        }
        add_claimable(&env, &operator, &operator, amount - credited);
        bump_instance(&env);
        RevenueReceived { operator, amount }.publish(&env);
    }

    /// Pays `recipient` everything it can claim from `operator`'s revenue.
    pub fn claim(env: Env, recipient: Address, operator: Address) -> i128 {
        recipient.require_auth();
        let amount = claimable_of(&env, &recipient, &operator);
        if amount == 0 {
            panic_with_error!(&env, RevenueError::NothingToClaim);
        }
        write_claimable(&env, &recipient, &operator, 0);
        token::TokenClient::new(&env, &get_address(&env, &DataKey::Token)).transfer(
            &env.current_contract_address(),
            &recipient,
            &amount,
        );
        bump_instance(&env);
        Claimed {
            recipient,
            operator,
            amount,
        }
        .publish(&env);
        amount
    }

    /// `operator`'s split; all to the operator when none is configured.
    pub fn split(env: Env, operator: Address) -> Vec<(Address, u32)> {
        split_of(&env, &operator)
    }

    /// What `recipient` can claim from `operator`'s revenue now.
    pub fn claimable(env: Env, recipient: Address, operator: Address) -> i128 {
        claimable_of(&env, &recipient, &operator)
    }

    /// Hands the admin role to `new_admin`; both must sign.
    pub fn set_admin(env: Env, new_admin: Address) {
        get_address(&env, &DataKey::Admin).require_auth();
        new_admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &new_admin);
        bump_instance(&env);
        AdminChanged { new_admin }.publish(&env);
    }

    /// Proposes installing `wasm_hash` after `UPGRADE_DELAY_LEDGERS`. A new
    /// proposal replaces a pending one and restarts the delay.
    pub fn propose_upgrade(env: Env, wasm_hash: BytesN<32>) {
        get_address(&env, &DataKey::Admin).require_auth();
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
        get_address(&env, &DataKey::Admin).require_auth();
        let pending: PendingUpgrade = match env.storage().instance().get(&DataKey::PendingUpgrade) {
            Some(pending) => pending,
            None => panic_with_error!(&env, RevenueError::UpgradeNotProposed),
        };
        if env.ledger().sequence() < pending.executable_at {
            panic_with_error!(&env, RevenueError::UpgradeDelayNotElapsed);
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
