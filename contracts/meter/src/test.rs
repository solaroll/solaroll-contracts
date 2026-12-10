extern crate std;

use super::*;
use soroban_sdk::{testutils::Address as _, Env};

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
