#![cfg_attr(not(feature = "export-abi"), no_main)]
extern crate alloc;

use stylus_sdk::prelude::*;
use stylus_sdk::alloy_primitives::{Address, U256};

sol_storage! {
    #[entrypoint]
    pub struct MockUSDG {
        mapping(address => uint256) balances;
        mapping(address => mapping(address => uint256)) allowances;
        uint256 total_supply;
    }
}

#[public]
impl MockUSDG {
    pub fn mint(&mut self, to: Address, amount: U256) {
        let current = self.balances.get(to);
        self.balances.setter(to).set(current + amount);
        let ts = self.total_supply.get();
        self.total_supply.set(ts + amount);
    }

    pub fn balance_of(&self, owner: Address) -> U256 {
        self.balances.get(owner)
    }

    pub fn approve(&mut self, spender: Address, amount: U256) -> bool {
        self.allowances.setter(self.vm().msg_sender()).setter(spender).set(amount);
        true
    }

    pub fn allowance(&self, owner: Address, spender: Address) -> U256 {
        self.allowances.get(owner).get(spender)
    }

    pub fn transfer(&mut self, to: Address, amount: U256) -> bool {
        let from = self.vm().msg_sender();
        self._transfer(from, to, amount)
    }

    pub fn transfer_from(&mut self, from: Address, to: Address, amount: U256) -> bool {
        let spender = self.vm().msg_sender();
        let current_allowance = self.allowances.get(from).get(spender);
        assert!(current_allowance >= amount, "insufficient allowance");
        self.allowances.setter(from).setter(spender).set(current_allowance - amount);
        self._transfer(from, to, amount)
    }

    fn _transfer(&mut self, from: Address, to: Address, amount: U256) -> bool {
        let from_balance = self.balances.get(from);
        assert!(from_balance >= amount, "insufficient balance");
        self.balances.setter(from).set(from_balance - amount);
        let to_balance = self.balances.get(to);
        self.balances.setter(to).set(to_balance + amount);
        true
    }
}
