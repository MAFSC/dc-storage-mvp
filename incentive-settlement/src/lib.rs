#![cfg_attr(not(feature = "export-abi"), no_main)]
extern crate alloc;

use alloc::vec::Vec;
use stylus_sdk::prelude::*;
use stylus_sdk::alloy_primitives::{Address, U256};
use alloy_sol_types::sol;

// Определяем события
sol! {
    event EscrowCreated(uint256 indexed deal_id, address indexed client, address indexed node, uint256 amount);
    event EscrowReleased(uint256 indexed deal_id, address indexed node, uint256 amount);
    event SlashedDowntime(address indexed node, uint256 amount, uint256 tb, uint256 days_down);
    event SlashedDataLoss(uint256 indexed deal_id, address indexed node, address indexed client, uint256 amount);
    event StakeDeposited(address indexed node, uint256 amount);
    event RewardsWithdrawn(address indexed node, uint256 amount);
}

sol_storage! {
    #[entrypoint]
    pub struct IncentiveSettlement {
        address reputation_manager;
        address route_engine;
        address usdg_token;
        address treasury;
        address indexer_address;
        mapping(address => uint256) pending_rewards;
        mapping(address => uint256) stakes;
        mapping(uint256 => EscrowDeal) escrows;
    }
}

// Вложенная структура для хранения данных эскроу
sol_storage! {
    pub struct EscrowDeal {
        address client;
        address node;
        uint256 amount;
        uint256 unlock_time;
        bool is_slashed;
    }
}

sol_interface! {
    interface IReputationManager {
        function getReputation(address node) external view returns (uint256);
    }
    interface IERC20 {
        function transferFrom(address from, address to, uint256 amount) external returns (bool);
        function transfer(address to, uint256 amount) external returns (bool);
        function balanceOf(address account) external view returns (uint256);
    }
}

#[public]
impl IncentiveSettlement {
    pub fn initialize(
        &mut self,
        reputation: Address,
        router: Address,
        usdg: Address,
        treasury_addr: Address,
        indexer: Address,
    ) {
        self.reputation_manager.set(reputation);
        self.route_engine.set(router);
        self.usdg_token.set(usdg);
        self.treasury.set(treasury_addr);
        self.indexer_address.set(indexer);
    }

    // === ЭСКРОУ ===
    pub fn create_escrow(&mut self, deal_id: U256, node: Address, amount: U256) {
        let sender = self.vm().msg_sender();
        
        // 1. Проверяем, что у узла достаточно стейка для обеспечения сделки
        let current_stake = self.stakes.get(node);
        assert!(current_stake >= amount, "Node stake insufficient for escrow");

        // 2. Переводим USDG от клиента на контракт
        let usdg_addr = self.usdg_token.get();
        let usdg = IERC20::new(usdg_addr);
        let config = Call::new_mutating(self);
        let ok = usdg
            .transfer_from(self.vm(), config, sender, self.vm().contract_address(), amount)
            .unwrap_or(false);
        assert!(ok, "USDG transferFrom failed (approve first)");

        let unlock_time = self.vm().block_timestamp() + 2592000; // 30 дней

        // 3. Блокируем средства в отдельном "пуле" (просто храним в структуре)
        let mut deal = self.escrows.setter(deal_id);
        deal.client.set(sender);
        deal.node.set(node);
        deal.amount.set(amount);
        deal.unlock_time.set(U256::from(unlock_time));
        deal.is_slashed.set(false);

        self.vm().log(EscrowCreated { deal_id, client: sender, node, amount });
    }

    // === МЯГКИЙ ШТРАФ (down-time) ===
    pub fn slash_downtime(&mut self, node: Address, storage_tb: U256, days_down: U256) {
        assert_eq!(self.vm().msg_sender(), self.indexer_address.get(), "Only indexer");

        let penalty_per_tb_day = U256::from(20_000); // 0.02 USDG
        let penalty = storage_tb * days_down * penalty_per_tb_day;

        let current = self.stakes.get(node);
        let actual_penalty = if current > penalty { penalty } else { current };
        if actual_penalty == U256::ZERO {
            return;
        }
        self.stakes.setter(node).set(current - actual_penalty);

        let treasury_addr = self.treasury.get();
        let usdg_addr = self.usdg_token.get();
        let usdg = IERC20::new(usdg_addr);
        let config = Call::new_mutating(self);
        let _ = usdg.transfer(self.vm(), config, treasury_addr, actual_penalty);

        self.vm().log(SlashedDowntime { node, amount: actual_penalty, tb: storage_tb, days_down });
    }

    // === ЖЁСТКИЙ ШТРАФ (потеря данных) ===
    pub fn slash_data_loss(&mut self, deal_id: U256) {
        assert_eq!(self.vm().msg_sender(), self.indexer_address.get(), "Only indexer");

        let deal = self.escrows.get(deal_id);
        let is_slashed = deal.is_slashed.get();
        assert!(!is_slashed, "Already slashed");
        
        let amount = deal.amount.get();
        assert!(amount > U256::ZERO, "Deal empty");

        let node = deal.node.get();
        let client = deal.client.get();

        // 1. Штрафуем узел (списываем из его стейка в казну)
        let current_stake = self.stakes.get(node);
        let actual_penalty = if current_stake > amount { amount } else { current_stake };
        self.stakes.setter(node).set(current_stake - actual_penalty);

        let treasury_addr = self.treasury.get();
        let usdg_addr = self.usdg_token.get();
        let usdg = IERC20::new(usdg_addr);
        let config = Call::new_mutating(self);
        
        if actual_penalty > U256::ZERO {
            let _ = usdg.transfer(self.vm(), config, treasury_addr, actual_penalty);
        }

        // 2. Возвращаем клиенту его средства из заблокированного пула
        // (Используем оставшиеся свободные USDG на контракте, которые принадлежат клиенту)
        let config2 = Call::new_mutating(self);
        let ok = usdg.transfer(self.vm(), config2, client, amount).unwrap_or(false);
        assert!(ok, "Failed to refund client");

        // 3. Помечаем сделку как слэшнутую
        self.escrows.setter(deal_id).is_slashed.set(true);

        self.vm().log(SlashedDataLoss { deal_id, node, client, amount });
    }

    // === СТЕЙК ===
    pub fn deposit_stake(&mut self, amount: U256) {
        let sender = self.vm().msg_sender();
        let usdg_addr = self.usdg_token.get();
        let usdg = IERC20::new(usdg_addr);
        let config = Call::new_mutating(self);
        let ok = usdg
            .transfer_from(self.vm(), config, sender, self.vm().contract_address(), amount)
            .unwrap_or(false);
        assert!(ok, "Stake transferFrom failed");

        let current = self.stakes.get(sender);
        self.stakes.setter(sender).set(current + amount);
        self.vm().log(StakeDeposited { node: sender, amount });
    }

    // === ОПЛАТА ЗА ИЗВЛЕЧЕНИЕ ===
    pub fn pay_for_retrieval(&mut self, nodes: Vec<Address>, amount: U256) {
        self._pay_with_bonus(nodes, amount, U256::ZERO, 0u32);
    }

    pub fn pay_for_hot_retrieval(
        &mut self,
        nodes: Vec<Address>,
        amount: U256,
        hotness_bonus_bps: U256,
        hot_node_index: u32,
    ) {
        assert!((hot_node_index as usize) < nodes.len(), "Invalid hot node index");
        self._pay_with_bonus(nodes, amount, hotness_bonus_bps, hot_node_index);
    }

    fn _pay_with_bonus(
        &mut self,
        nodes: Vec<Address>,
        amount: U256,
        hotness_bonus_bps: U256,
        hot_node_index: u32,
    ) {
        assert!(!nodes.is_empty(), "No nodes provided");
        assert!(amount > U256::ZERO, "Amount must be positive");

        let sender = self.vm().msg_sender();
        let usdg_addr = self.usdg_token.get();
        let usdg = IERC20::new(usdg_addr);
        let config = Call::new_mutating(self);
        let ok = usdg
            .transfer_from(self.vm(), config, sender, self.vm().contract_address(), amount)
            .unwrap_or(false);
        assert!(ok, "USDG transferFrom failed");

        let rep_addr = self.reputation_manager.get();
        let rep_contract = IReputationManager::new(rep_addr);

        let mut total_weight = U256::ZERO;
        let mut weights: Vec<U256> = Vec::new();
        for i in 0..nodes.len() {
            let config = Call::new();
            let rep = rep_contract
                .get_reputation(self.vm(), config, nodes[i])
                .unwrap_or(U256::ZERO);
            let base = if rep == U256::ZERO { U256::from(1) } else { rep };
            let weight = if i == hot_node_index as usize && hotness_bonus_bps > U256::ZERO {
                base * (U256::from(10000) + hotness_bonus_bps) / U256::from(10000)
            } else {
                base
            };
            weights.push(weight);
            total_weight += weight;
        }

        for i in 0..nodes.len() {
            let share = amount * weights[i] / total_weight;
            let current = self.pending_rewards.get(nodes[i]);
            self.pending_rewards.setter(nodes[i]).set(current + share);
        }
    }

    pub fn withdraw(&mut self) -> Result<(), Vec<u8>> {
        let sender = self.vm().msg_sender();
        let amount = self.pending_rewards.get(sender);
        assert!(amount > U256::ZERO, "Nothing to withdraw");

        self.pending_rewards.setter(sender).set(U256::ZERO);

        let usdg_addr = self.usdg_token.get();
        let usdg = IERC20::new(usdg_addr);
        let config = Call::new_mutating(self);
        let ok = usdg.transfer(self.vm(), config, sender, amount).unwrap_or(false);
        assert!(ok, "USDG transfer failed");

        self.vm().log(RewardsWithdrawn { node: sender, amount });
        Ok(())
    }

    // === ГЕТТЕРЫ ===
    pub fn get_stake(&self, node: Address) -> U256 { self.stakes.get(node) }
    pub fn get_pending_reward(&self, node: Address) -> U256 { self.pending_rewards.get(node) }
    pub fn get_treasury(&self) -> Address { self.treasury.get() }
    pub fn get_indexer(&self) -> Address { self.indexer_address.get() }
    pub fn get_escrow_amount(&self, deal_id: U256) -> U256 { self.escrows.get(deal_id).amount.get() }
    pub fn is_escrow_slashed(&self, deal_id: U256) -> bool { self.escrows.get(deal_id).is_slashed.get() }
}
