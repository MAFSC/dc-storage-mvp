#![cfg_attr(not(feature = "export-abi"), no_main)]
extern crate alloc;

use alloc::vec::Vec;
use stylus_sdk::prelude::*;
use stylus_sdk::alloy_primitives::{Address, U256};

sol_storage! {
    #[entrypoint]
    pub struct RouteEngine {
        address latency_oracle;
        address node_registry;
    }
}

sol_interface! {
    interface ILatencyOracle {
        function getLatency(uint16 from_cluster, uint16 to_cluster) external view returns (uint256);
    }
    interface INodeRegistry {
        function getNodeCluster(address node) external view returns (uint16);
    }
}

#[public]
impl RouteEngine {
    pub fn initialize(&mut self, oracle: Address, registry: Address) {
        self.latency_oracle.set(oracle);
        self.node_registry.set(registry);
    }

    /// resolveRoute: возвращает список узлов, отсортированных по задержке
    /// (от минимальной к максимальной) относительно кластера клиента.
    /// candidates — до 5 адресов узлов.
    pub fn resolve_route(
        &self,
        client_cluster: u16,
        candidates: Vec<Address>,
    ) -> Vec<Address> {
        let n = candidates.len();
        if n == 0 {
            return Vec::new();
        }

        let oracle_addr = self.latency_oracle.get();
        let registry_addr = self.node_registry.get();
        let oracle = ILatencyOracle::new(oracle_addr);
        let registry = INodeRegistry::new(registry_addr);

        // Считаем задержку для каждого кандидата
        let mut latencies: Vec<U256> = Vec::new();
        for i in 0..n {
            let node = candidates[i];
            let config = Call::new();
            let node_cluster: u16 = registry
                .get_node_cluster(self.vm(), config, node)
                .unwrap_or(0);

            let config2 = Call::new();
            let lat = oracle
                .get_latency(self.vm(), config2, client_cluster, node_cluster)
                .unwrap_or(U256::ZERO);
            latencies.push(lat);
        }

        // Простая сортировка пузырьком
        let mut result = candidates.clone();
        for i in 0..n {
            for j in 0..(n - i - 1) {
                if latencies[j] > latencies[j + 1] {
                    latencies.swap(j, j + 1);
                    result.swap(j, j + 1);
                }
            }
        }

        result
    }

    pub fn get_latency_oracle(&self) -> Address {
        self.latency_oracle.get()
    }

    pub fn get_node_registry(&self) -> Address {
        self.node_registry.get()
    }
}
