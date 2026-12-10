extern crate std;

use super::*;
use soroban_sdk::{testutils::Address as _, Env};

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
