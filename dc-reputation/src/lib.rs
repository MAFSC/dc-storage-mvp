#![cfg_attr(not(feature = "export-abi"), no_main)]
extern crate alloc;

use stylus_sdk::prelude::*;
use stylus_sdk::alloy_primitives::{Address, U256};

sol_storage! {
    #[entrypoint]
    pub struct ReputationManager {
        mapping(address => uint256) reputation_scores;
        mapping(address => uint256) last_update_times;
    }
}

#[public]
impl ReputationManager {
    pub fn update_reputation(&mut self, node: Address) -> U256 {
        let current = self.reputation_scores.get(node);
        let new_score = current + U256::from(1);
        let timestamp = self.vm().block_timestamp();
        self.reputation_scores.setter(node).set(new_score);
        self.last_update_times.setter(node).set(U256::from(timestamp));
        new_score
    }

    pub fn get_reputation(&self, node: Address) -> U256 {
        self.reputation_scores.get(node)
    }
}
