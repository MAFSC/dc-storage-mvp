#![cfg_attr(not(feature = "export-abi"), no_main)]
extern crate alloc;

use stylus_sdk::prelude::*;
use stylus_sdk::alloy_primitives::{Address, Uint, U256};

// Псевдоним для Uint16 — так удобнее читать код
type Uint16 = Uint<16, 1>;

sol_storage! {
    #[entrypoint]
    pub struct NodeRegistry {
        mapping(address => uint16) node_clusters;
        mapping(address => uint256) latency_0;
        mapping(address => uint256) latency_1;
        mapping(address => uint256) latency_2;
        mapping(address => uint256) latency_3;
        mapping(address => bool) is_registered;
        mapping(address => uint256) stakes;
    }
}

#[public]
impl NodeRegistry {
    pub fn register_node(
        &mut self,
        cluster_id: u16,
        lat0: U256,
        lat1: U256,
        lat2: U256,
        lat3: U256,
    ) {
        let sender = self.vm().msg_sender();
        // Явно конвертируем u16 в Uint16
        self.node_clusters
            .setter(sender)
            .set(Uint16::from(cluster_id));
        self.latency_0.setter(sender).set(lat0);
        self.latency_1.setter(sender).set(lat1);
        self.latency_2.setter(sender).set(lat2);
        self.latency_3.setter(sender).set(lat3);
        self.is_registered.setter(sender).set(true);
    }

    pub fn get_node_cluster(&self, node: Address) -> Uint16 {
        self.node_clusters.get(node)
    }

    pub fn get_latency(&self, node: Address, index: u8) -> U256 {
        match index {
            0 => self.latency_0.get(node),
            1 => self.latency_1.get(node),
            2 => self.latency_2.get(node),
            3 => self.latency_3.get(node),
            _ => U256::ZERO,
        }
    }
    #[payable]
pub fn stake(&mut self) {
    let sender = self.vm().msg_sender();
    let amount = self.vm().msg_value();
    let current = self.stakes.get(sender);
    self.stakes.setter(sender).set(current + amount);
    } 

    pub fn get_stake(&self, node: Address) -> U256 {
        self.stakes.get(node)
    }

    pub fn slash_stake(&mut self, node: Address, amount: U256) {
        let current = self.stakes.get(node);
        let penalty = if current > amount { amount } else { current };
        self.stakes.setter(node).set(current - penalty);
    }

    pub fn is_node_registered(&self, node: Address) -> bool {
        self.is_registered.get(node)
    }
}
