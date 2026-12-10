extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    vec, Env,
};

struct Setup<'a> {
    env: Env,
    revenue: RevenueClient<'a>,
    token: TokenClient<'a>,
    minter: StellarAssetClient<'a>,
    meter: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let asset = env.register_stellar_asset_contract_v2(admin.clone());
    let id = env.register(Revenue, (admin, asset.address()));
    let revenue = RevenueClient::new(&env, &id);
    let meter = Address::generate(&env);
    revenue.set_meter_contract(&meter);
    Setup {
        token: TokenClient::new(&env, &asset.address()),
        minter: StellarAssetClient::new(&env, &asset.address()),
        revenue,
        meter,
        env,
    }
}

/// What the meter contract does: transfer the charge here, then report it.
fn pay_in(s: &Setup, operator: &Address, amount: i128) {
    s.minter.mint(&s.revenue.address, &amount);
    s.revenue.receive(&s.meter, operator, &amount);
}

#[test]
fn constructor_stores_admin_and_token_and_leaves_the_meter_contract_unset() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let id = env.register(Revenue, (admin.clone(), token.clone()));
    let revenue = RevenueClient::new(&env, &id);

    assert_eq!(revenue.admin(), admin);
    assert_eq!(revenue.token(), token);
    assert_eq!(revenue.meter_contract(), None);
}

#[test]
fn meter_contract_is_set_once() {
    let s = setup();
    assert_eq!(s.revenue.meter_contract(), Some(s.meter.clone()));
    let other = Address::generate(&s.env);
    assert_eq!(
        s.revenue.try_set_meter_contract(&other),
        Err(Ok(RevenueError::MeterContractAlreadySet.into()))
    );
}

#[test]
fn receive_needs_the_meter_contract() {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(Revenue, (Address::generate(&env), Address::generate(&env)));
    let revenue = RevenueClient::new(&env, &id);
    let operator = Address::generate(&env);
    assert_eq!(
        revenue.try_receive(&Address::generate(&env), &operator, &10),
        Err(Ok(RevenueError::MeterContractNotSet.into()))
    );
}

#[test]
fn receive_rejects_other_callers_and_empty_amounts() {
    let s = setup();
    let operator = Address::generate(&s.env);
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.revenue.try_receive(&stranger, &operator, &10),
        Err(Ok(RevenueError::NotMeterContract.into()))
    );
    assert_eq!(
        s.revenue.try_receive(&s.meter, &operator, &0),
        Err(Ok(RevenueError::InvalidAmount.into()))
    );
}

#[test]
fn an_operator_without_a_split_gets_everything() {
    let s = setup();
    let operator = Address::generate(&s.env);
    pay_in(&s, &operator, 1_000);
    assert_eq!(
        s.revenue.split(&operator),
        vec![&s.env, (operator.clone(), 10_000)]
    );
    assert_eq!(s.revenue.claimable(&operator, &operator), 1_000);
}

#[test]
fn a_split_adds_up_exactly_with_the_remainder_to_the_operator() {
    let s = setup();
    let operator = Address::generate(&s.env);
    let investor_a = Address::generate(&s.env);
    let investor_b = Address::generate(&s.env);
    s.revenue.configure(
        &operator,
        &vec![
            &s.env,
            (operator.clone(), 3_334),
            (investor_a.clone(), 3_333),
            (investor_b.clone(), 3_333),
        ],
    );

    pay_in(&s, &operator, 100);

    // 33.34 -> 33, 33.33 -> 33, 33.33 -> 33, remainder 1 to the operator.
    assert_eq!(s.revenue.claimable(&operator, &operator), 34);
    assert_eq!(s.revenue.claimable(&investor_a, &operator), 33);
    assert_eq!(s.revenue.claimable(&investor_b, &operator), 33);
    assert_eq!(s.token.balance(&s.revenue.address), 100);
}

#[test]
fn the_remainder_goes_to_an_operator_outside_its_own_split() {
    let s = setup();
    let operator = Address::generate(&s.env);
    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    s.revenue.configure(
        &operator,
        &vec![&s.env, (a.clone(), 5_000), (b.clone(), 5_000)],
    );
    pay_in(&s, &operator, 3);
    assert_eq!(s.revenue.claimable(&a, &operator), 1);
    assert_eq!(s.revenue.claimable(&b, &operator), 1);
    assert_eq!(s.revenue.claimable(&operator, &operator), 1);
}

#[test]
fn configure_rejects_bad_splits() {
    let s = setup();
    let env = &s.env;
    let operator = Address::generate(env);
    let a = Address::generate(env);

    assert_eq!(
        s.revenue.try_configure(&operator, &vec![env]),
        Err(Ok(RevenueError::SharesNotFull.into()))
    );
    assert_eq!(
        s.revenue
            .try_configure(&operator, &vec![env, (a.clone(), 9_999)]),
        Err(Ok(RevenueError::SharesNotFull.into()))
    );
    assert_eq!(
        s.revenue.try_configure(
            &operator,
            &vec![env, (a.clone(), 10_000), (operator.clone(), 0)]
        ),
        Err(Ok(RevenueError::InvalidShare.into()))
    );
    assert_eq!(
        s.revenue.try_configure(
            &operator,
            &vec![env, (a.clone(), 5_000), (a.clone(), 5_000)]
        ),
        Err(Ok(RevenueError::InvalidShare.into()))
    );

    let mut many = vec![env];
    for _ in 0..21 {
        many.push_back((Address::generate(env), 1));
    }
    assert_eq!(
        s.revenue.try_configure(&operator, &many),
        Err(Ok(RevenueError::TooManyRecipients.into()))
    );

    s.revenue
        .configure(&operator, &vec![env, (a.clone(), 10_000)]);
    assert_eq!(
        s.revenue.try_configure(&operator, &vec![env, (a, 10_000)]),
        Err(Ok(RevenueError::AlreadyConfigured.into()))
    );
}

#[test]
fn claim_pays_everything_once() {
    let s = setup();
    let operator = Address::generate(&s.env);
    pay_in(&s, &operator, 500);
    pay_in(&s, &operator, 250);

    assert_eq!(s.revenue.claim(&operator, &operator), 750);
    assert_eq!(s.token.balance(&operator), 750);
    assert_eq!(s.token.balance(&s.revenue.address), 0);
    assert_eq!(s.revenue.claimable(&operator, &operator), 0);
    assert_eq!(
        s.revenue.try_claim(&operator, &operator),
        Err(Ok(RevenueError::NothingToClaim.into()))
    );
}

#[test]
fn admin_changes_hands() {
    let s = setup();
    let new_admin = Address::generate(&s.env);
    s.revenue.set_admin(&new_admin);
    assert_eq!(s.revenue.admin(), new_admin);
}

#[test]
fn upgrade_needs_a_proposal_and_the_delay() {
    let s = setup();
    assert_eq!(
        s.revenue.try_execute_upgrade(),
        Err(Ok(RevenueError::UpgradeNotProposed.into()))
    );
    s.revenue
        .propose_upgrade(&BytesN::from_array(&s.env, &[1; 32]));
    s.env
        .ledger()
        .with_mut(|l| l.sequence_number += UPGRADE_DELAY_LEDGERS - 1);
    assert_eq!(
        s.revenue.try_execute_upgrade(),
        Err(Ok(RevenueError::UpgradeDelayNotElapsed.into()))
    );
}
