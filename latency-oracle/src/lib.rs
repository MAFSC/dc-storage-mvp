#![cfg_attr(not(feature = "export-abi"), no_main)]
extern crate alloc;

use stylus_sdk::prelude::*;
use stylus_sdk::alloy_primitives::{Address, Uint, U256};

type Uint16 = Uint<16, 1>;

sol_storage! {
    #[entrypoint]
    pub struct LatencyOracle {
        address node_registry;
        mapping(uint256 => uint256) latency_matrix;
        mapping(uint256 => uint256) update_count;
    }
}

sol_interface! {
    interface INodeRegistry {
        function isNodeRegistered(address node) external view returns (bool);
    }
}

#[public]
impl LatencyOracle {
    pub fn initialize(&mut self, registry: Address) {
        self.node_registry.set(registry);
    }

    pub fn update_latency(&mut self, from_cluster: Uint16, to_cluster: Uint16, latency_ms: U256) {
        let sender = self.vm().msg_sender();
        let registry_addr = self.node_registry.get();
        
        // Используем новый способ инициализации интерфейса
        let registry_contract = INodeRegistry::new(registry_addr);
        
        // Важно: для вызова view-метода нужен Call::new()
        let call_config = Call::new();
        
        // Вызов внешнего контракта
        let is_reg = registry_contract
            .is_node_registered(self.vm(), call_config, sender)
            .unwrap_or(false);
        
        assert!(is_reg, "Sender not registered in NodeRegistry");

        let from: u16 = from_cluster.try_into().unwrap();
        let to: u16 = to_cluster.try_into().unwrap();
        let key = U256::from(from as u64 * 20 + to as u64);

        self.latency_matrix.setter(key).set(latency_ms);
        let cnt = self.update_count.get(key);
        self.update_count.setter(key).set(cnt + U256::from(1));
    }

    pub fn get_latency(&self, from_cluster: Uint16, to_cluster: Uint16) -> U256 {
        let from: u16 = from_cluster.try_into().unwrap();
        let to: u16 = to_cluster.try_into().unwrap();
        let key = U256::from(from as u64 * 20 + to as u64);
        self.latency_matrix.get(key)
    }

    pub fn get_update_count(&self, from_cluster: Uint16, to_cluster: Uint16) -> U256 {
        let from: u16 = from_cluster.try_into().unwrap();
        let to: u16 = to_cluster.try_into().unwrap();
        let key = U256::from(from as u64 * 20 + to as u64);
        self.update_count.get(key)
    }
}
