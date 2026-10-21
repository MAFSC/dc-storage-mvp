# Decentralized Data Center MVP

## Architecture
- 5 Stylus contracts (ReputationManager, NodeRegistry, LatencyOracle, RouteEngine, IncentiveSettlement)
- Off-chain: dc-indexer (CID→nodes), dc-node (storage), dc-client (encrypt/shard/publish/retrieve)

## Deployed Contracts (Local Nitro Devnode, Chain ID 412346)
- ReputationManager:   0x525c2aBA45F66987217323E8a05EA400C65D06DC
- NodeRegistry:        0xdb2d15a3eb70c347e0d2c2c7861cafb946baab48
- LatencyOracle:       0x47cec0749bd110bc11f9577a70061202b1b6c034
- RouteEngine:         0x79b994d378518eae46917aa19f05ce6545faac26
- IncentiveSettlement: 0xb8f30164c4d1f62155f7a1115e68e605069689e4

## End-to-End Test Result
Encrypted 82 bytes → 6 shards (4+2 Reed-Solomon) → published to node:4001
→ registered in indexer:3000 → downloaded → reconstructed → decrypted
→ "Full cycle OK"

## Run Order
1. nitro-devnode: ./run-dev-node.sh          (port 8547)
2. dc-indexer:    cargo run                   (port 3000)
3. dc-node:       cargo run                   (port 4001)
4. dc-client:     cargo run
