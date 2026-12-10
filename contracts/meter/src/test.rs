extern crate std;

use super::*;
use ed25519_dalek::{Signer, SigningKey};
use soroban_sdk::{
    testutils::{Address as _, Events, Ledger},
    token::{StellarAssetClient, TokenClient},
    vec, Env, Event as _,
};

// Built by `stellar contract build` before the tests run (CI does this first).
mod revenue_wasm {
    soroban_sdk::contractimport!(file = "../../target/wasm32v1-none/release/solaroll_revenue.wasm");
}

/// 0.2 USDC per kWh at 7 decimals.
const TARIFF: i128 = 2_000_000;

struct Setup<'a> {
    env: Env,
    meter: MeterContractClient<'a>,
    revenue: revenue_wasm::Client<'a>,
    token: TokenClient<'a>,
    gateway: Address,
    operator: Address,
    household: Address,
    device: SigningKey,
    id: BytesN<32>,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let asset = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let revenue_id = env.register(revenue_wasm::WASM, (admin.clone(), asset.clone()));
    let gateway = Address::generate(&env);
    let meter_id = env.register(
        MeterContract,
        (admin, asset.clone(), revenue_id.clone(), gateway.clone()),
    );
    let revenue = revenue_wasm::Client::new(&env, &revenue_id);
    revenue.set_meter_contract(&meter_id);

    let meter = MeterContractClient::new(&env, &meter_id);
    let operator = Address::generate(&env);
    let household = Address::generate(&env);
    let device = SigningKey::from_bytes(&[42; 32]);
    let id = BytesN::from_array(&env, &[9; 32]);
    meter.register_meter(
        &operator,
        &id,
        &BytesN::from_array(&env, &device.verifying_key().to_bytes()),
        &household,
        &TARIFF,
    );
    StellarAssetClient::new(&env, &asset).mint(&household, &1_000_000_000);
    Setup {
        token: TokenClient::new(&env, &asset),
        meter,
        revenue,
        gateway,
        operator,
        household,
        device,
        id,
        env,
    }
}

fn sign(s: &Setup, wh: u64, seq: u64) -> BytesN<64> {
    let message = usage_message(&s.env, &s.id, wh, seq);
    let mut bytes = std::vec![0u8; message.len() as usize];
    message.copy_into_slice(&mut bytes);
    BytesN::from_array(&s.env, &s.device.sign(&bytes).to_bytes())
}

fn report(s: &Setup, wh: u64, seq: u64) {
    s.meter
        .report_usage(&s.gateway, &s.id, &wh, &seq, &sign(s, wh, seq));
}

/// SPEC.md "Conservation": meter holds all credit, revenue all claimables.
fn assert_conserved(s: &Setup, recipients: &[&Address]) {
    assert_eq!(s.token.balance(&s.meter.address), s.meter.credit(&s.id));
    let claimable: i128 = recipients
        .iter()
        .map(|r| s.revenue.claimable(r, &s.operator))
        .sum();
    assert_eq!(s.token.balance(&s.revenue.address), claimable);
}

#[test]
fn constructor_stores_admin_token_revenue_and_gateway() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let revenue = Address::generate(&env);
    let gateway = Address::generate(&env);

    let id = env.register(
        MeterContract,
        (
            admin.clone(),
            token.clone(),
            revenue.clone(),
            gateway.clone(),
        ),
    );
    let meter = MeterContractClient::new(&env, &id);

    assert_eq!(meter.admin(), admin);
    assert_eq!(meter.token(), token);
    assert_eq!(meter.revenue(), revenue);
    assert_eq!(meter.gateway(), gateway);
}

#[test]
fn a_new_meter_starts_with_zero_credit() {
    let s = setup();
    let meter = s.meter.get_meter(&s.id);
    assert_eq!(meter.credit, 0);
    assert_eq!(meter.last_seq, 0);
    assert_eq!(meter.operator, s.operator);
    assert_eq!(meter.household, s.household);
}

#[test]
fn register_rejects_duplicates_and_bad_tariffs() {
    let s = setup();
    let key = BytesN::from_array(&s.env, &[1; 32]);
    assert_eq!(
        s.meter
            .try_register_meter(&s.operator, &s.id, &key, &s.household, &TARIFF),
        Err(Ok(MeterError::MeterExists.into()))
    );
    let other = BytesN::from_array(&s.env, &[2; 32]);
    for tariff in [0, -1, solaroll_types::MAX_TARIFF + 1] {
        assert_eq!(
            s.meter
                .try_register_meter(&s.operator, &other, &key, &s.household, &tariff),
            Err(Ok(MeterError::InvalidTariff.into()))
        );
    }
}

#[test]
fn top_up_moves_tokens_into_credit() {
    let s = setup();
    s.meter.top_up(&s.household, &s.id, &5_000_000);
    assert_eq!(s.meter.credit(&s.id), 5_000_000);
    assert_eq!(s.token.balance(&s.meter.address), 5_000_000);

    assert_eq!(
        s.meter.try_top_up(&s.household, &s.id, &0),
        Err(Ok(MeterError::InvalidAmount.into()))
    );
    let unknown = BytesN::from_array(&s.env, &[3; 32]);
    assert_eq!(
        s.meter.try_top_up(&s.household, &unknown, &1),
        Err(Ok(MeterError::MeterNotFound.into()))
    );
}

#[test]
fn a_signed_report_charges_credit_and_pays_revenue() {
    let s = setup();
    s.meter.top_up(&s.household, &s.id, &10_000_000);

    // 1.5 kWh at 0.2 USDC/kWh = 0.3 USDC.
    report(&s, 1_500, 1);

    assert_eq!(s.meter.credit(&s.id), 7_000_000);
    assert_eq!(s.revenue.claimable(&s.operator, &s.operator), 3_000_000);
    assert_eq!(s.meter.get_meter(&s.id).last_seq, 1);
    assert_conserved(&s, &[&s.operator]);
}

#[test]
fn only_the_gateway_may_report() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.meter
            .try_report_usage(&stranger, &s.id, &1, &1, &sign(&s, 1, 1)),
        Err(Ok(MeterError::NotGateway.into()))
    );
    let unknown = BytesN::from_array(&s.env, &[3; 32]);
    assert_eq!(
        s.meter
            .try_report_usage(&s.gateway, &unknown, &1, &1, &sign(&s, 1, 1)),
        Err(Ok(MeterError::MeterNotFound.into()))
    );
}

#[test]
fn a_report_with_a_bad_signature_changes_nothing() {
    let s = setup();
    s.meter.top_up(&s.household, &s.id, &10_000_000);
    // Signed for 1 Wh, submitted as 1,000 Wh.
    let signature = sign(&s, 1, 1);
    assert!(s
        .meter
        .try_report_usage(&s.gateway, &s.id, &1_000, &1, &signature)
        .is_err());
    assert_eq!(s.meter.credit(&s.id), 10_000_000);
    assert_eq!(s.meter.get_meter(&s.id).last_seq, 0);
}

#[test]
fn a_replayed_or_older_report_is_refused() {
    let s = setup();
    s.meter.top_up(&s.household, &s.id, &10_000_000);
    report(&s, 100, 5);
    for seq in [5, 4] {
        assert_eq!(
            s.meter
                .try_report_usage(&s.gateway, &s.id, &100, &seq, &sign(&s, 100, seq)),
            Err(Ok(MeterError::ReplayedReport.into()))
        );
    }
    // Gaps are allowed.
    report(&s, 100, 9);
}

#[test]
fn the_charge_is_capped_at_credit_and_power_off_is_emitted_once() {
    let s = setup();
    s.meter.top_up(&s.household, &s.id, &1_000_000);

    // 10 kWh would cost 2 USDC; only 0.1 USDC is left.
    report(&s, 10_000, 1);
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.meter.address),
        std::vec![
            Usage {
                meter_id: s.id.clone(),
                wh: 10_000,
                charged: 1_000_000,
                credit: 0,
            }
            .to_xdr(&s.env, &s.meter.address),
            PowerOff {
                meter_id: s.id.clone()
            }
            .to_xdr(&s.env, &s.meter.address),
        ]
    );
    assert_eq!(s.meter.credit(&s.id), 0);

    // Already off: a further report charges nothing and does not repeat it.
    report(&s, 500, 2);
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.meter.address),
        std::vec![Usage {
            meter_id: s.id.clone(),
            wh: 500,
            charged: 0,
            credit: 0,
        }
        .to_xdr(&s.env, &s.meter.address)]
    );
    assert_eq!(s.revenue.claimable(&s.operator, &s.operator), 1_000_000);
    assert_conserved(&s, &[&s.operator]);
}

#[test]
fn only_the_operator_sets_a_valid_tariff() {
    let s = setup();
    s.meter.set_tariff(&s.operator, &s.id, &3_000_000);
    assert_eq!(s.meter.get_meter(&s.id).tariff_per_kwh, 3_000_000);
    assert_eq!(
        s.meter.try_set_tariff(&s.household, &s.id, &1),
        Err(Ok(MeterError::NotOperator.into()))
    );
    assert_eq!(
        s.meter.try_set_tariff(&s.operator, &s.id, &0),
        Err(Ok(MeterError::InvalidTariff.into()))
    );
}

#[test]
fn a_full_day_conserves_every_unit() {
    let s = setup();
    let investor = Address::generate(&s.env);
    s.revenue.configure(
        &s.operator,
        &vec![
            &s.env,
            (s.operator.clone(), 7_000),
            (investor.clone(), 3_000),
        ],
    );
    let everyone = [&s.operator, &investor];

    s.meter.top_up(&s.household, &s.id, &3_333_333);
    assert_conserved(&s, &everyone);
    for (seq, wh) in [(1, 777), (2, 1_234), (4, 3), (7, 50_000)] {
        report(&s, wh, seq);
        assert_conserved(&s, &everyone);
    }
    s.revenue.claim(&investor, &s.operator);
    assert_conserved(&s, &everyone);
    s.revenue.claim(&s.operator, &s.operator);
    assert_conserved(&s, &everyone);
    assert_eq!(s.token.balance(&s.revenue.address), 0);
    // Every unit topped up was charged and paid out.
    assert_eq!(
        s.token.balance(&s.operator) + s.token.balance(&investor),
        3_333_333
    );
}

#[test]
fn gateway_and_admin_can_change() {
    let s = setup();
    let new_gateway = Address::generate(&s.env);
    s.meter.set_gateway(&new_gateway);
    assert_eq!(s.meter.gateway(), new_gateway);
    let new_admin = Address::generate(&s.env);
    s.meter.set_admin(&new_admin);
    assert_eq!(s.meter.admin(), new_admin);
}

#[test]
fn upgrade_needs_a_proposal_and_the_delay() {
    let s = setup();
    assert_eq!(
        s.meter.try_execute_upgrade(),
        Err(Ok(MeterError::UpgradeNotProposed.into()))
    );
    s.meter
        .propose_upgrade(&BytesN::from_array(&s.env, &[1; 32]));
    s.env
        .ledger()
        .with_mut(|l| l.sequence_number += UPGRADE_DELAY_LEDGERS - 1);
    assert_eq!(
        s.meter.try_execute_upgrade(),
        Err(Ok(MeterError::UpgradeDelayNotElapsed.into()))
    );
}
