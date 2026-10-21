use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use ethers::prelude::*;
use ethers::contract::abigen;
use rand::RngCore;
use reed_solomon_erasure::galois_8::ReedSolomon;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

abigen!(
    RouteEngine,
    r#"[
        function resolveRoute(uint16 clientCluster, address[] candidates) external view returns (address[])
    ]"#,
);

const DATA_SHARDS: usize = 4;
const PARITY_SHARDS: usize = 2;
const INDEXER_URL: &str = "http://localhost:3000";
const ROUTE_ADDR: &str = "0x79b994d378518eae46917aa19f05ce6545faac26";
const RPC_URL: &str = "http://localhost:8547";

// Соответствие адреса узла -> HTTP-эндпоинт (в реальности — из NodeRegistry + DNS)
fn node_http_url(addr: Address) -> Option<&'static str> {
    if addr == "0x3f1Eae7D46d88F08fc2F8ed27FCb2AB183EB2d0E".parse().unwrap() {
        Some("http://localhost:4001")
    } else if addr == "0x70997970C51812dc3A010C7d01b50e0d17dc79C8".parse().unwrap() {
        Some("http://localhost:4002")
    } else {
        None
    }
}

#[derive(Serialize)]
struct StoreRequest { cid: String, shard_index: usize, data: String }
#[derive(Deserialize)]
struct ShardResponse { data: String }
#[derive(Serialize)]
struct RegisterRequest { cid: String, shard_index: usize, node_url: String }
#[derive(Deserialize)]
struct LookupResponse { nodes: Vec<String> }

fn encrypt(plaintext: &[u8]) -> ([u8; 32], Vec<u8>, Vec<u8>) {
    let mut key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ciphertext = cipher.encrypt(Nonce::from_slice(&nonce_bytes), plaintext).unwrap();
    (key, nonce_bytes.to_vec(), ciphertext)
}
fn decrypt(key: &[u8; 32], nonce: &[u8], ct: &[u8]) -> Vec<u8> {
    Aes256Gcm::new_from_slice(key).unwrap().decrypt(Nonce::from_slice(nonce), ct).unwrap()
}
fn split_shards(data: &[u8]) -> Vec<Vec<u8>> {
    let r = ReedSolomon::new(DATA_SHARDS, PARITY_SHARDS).unwrap();
    let len = (data.len() + DATA_SHARDS - 1) / DATA_SHARDS;
    let mut padded = data.to_vec();
    padded.resize(len * DATA_SHARDS, 0);
    let mut shards: Vec<Vec<u8>> = padded.chunks(len).map(|c| c.to_vec()).collect();
    for _ in 0..PARITY_SHARDS { shards.push(vec![0u8; len]); }
    r.encode(&mut shards).unwrap();
    shards
}
fn reconstruct(shards: Vec<Option<Vec<u8>>>, len: usize) -> Vec<u8> {
    let r = ReedSolomon::new(DATA_SHARDS, PARITY_SHARDS).unwrap();
    let mut s = shards;
    r.reconstruct(&mut s).unwrap();
    let mut out = Vec::new();
    for x in s.iter().take(DATA_SHARDS) { out.extend_from_slice(x.as_ref().unwrap()); }
    out.truncate(len);
    out
}
fn compute_cid(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    format!("sha256:{}", hex::encode(h.finalize()))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Получаем маршрут через RouteEngine
    let provider = Provider::<Http>::try_from(RPC_URL)?;
    let route = RouteEngine::new(ROUTE_ADDR.parse::<Address>()?, provider.into());
    let candidates: Vec<Address> = vec![
        "0x3f1Eae7D46d88F08fc2F8ed27FCb2AB183EB2d0E".parse()?,
        "0x70997970C51812dc3A010C7d01b50e0d17dc79C8".parse()?,
    ];
    let ordered: Vec<Address> = route.resolve_route(0u16, candidates).call().await?;
    println!("RouteEngine order: {:?}", ordered);

    // 2. Преобразуем в HTTP-адреса (первый в маршруте — целевой)
    let mut node_urls: Vec<&'static str> = Vec::new();
    for a in &ordered {
        if let Some(u) = node_http_url(*a) { node_urls.push(u); }
    }
    if node_urls.is_empty() { return Err("no reachable nodes in route".into()); }

    // 3. Шифрование + нарезка
    let client = Client::new();
    let plaintext = b"Hello, decentralized data center! This is a test file for the MVP.";
    let (key, nonce, ciphertext) = encrypt(plaintext);
    let cid = compute_cid(&ciphertext);
    let shards = split_shards(&ciphertext);
    println!("Encrypted: {} bytes, CID: {}, Shards: {}", ciphertext.len(), cid, shards.len());

    // 4. Публикация: шард i -> node_urls[i % len]
    for (i, shard) in shards.iter().enumerate() {
        let node_url = node_urls[i % node_urls.len()];
        client.post(format!("{}/store", node_url))
            .json(&StoreRequest { cid: cid.clone(), shard_index: i, data: hex::encode(shard) })
            .send().await?.error_for_status()?;
        client.post(format!("{}/register", INDEXER_URL))
            .json(&RegisterRequest { cid: cid.clone(), shard_index: i, node_url: node_url.to_string() })
            .send().await?.error_for_status()?;
    }

    // 5. Скачивание всех 6 шардов
    let mut downloaded: Vec<Option<Vec<u8>>> = vec![None; shards.len()];
    for i in 0..shards.len() {
        let lookup: LookupResponse = client.get(format!("{}/lookup/{}/{}", INDEXER_URL, cid, i))
            .send().await?.json().await?;
        for node_url in lookup.nodes {
            if let Ok(r) = client.get(format!("{}/shard/{}/{}", node_url, cid, i)).send().await {
                if let Ok(body) = r.json::<ShardResponse>().await {
                    if let Ok(bytes) = hex::decode(&body.data) {
                        downloaded[i] = Some(bytes);
                        println!("Shard {} ← {}", i, node_url);
                        break;
                    }
                }
            }
        }
    }

    let reconstructed = reconstruct(downloaded, ciphertext.len());
    let decrypted = decrypt(&key, &nonce, &reconstructed);
    println!("Decrypted: {:?}", String::from_utf8_lossy(&decrypted));
    assert_eq!(&decrypted, plaintext, "Data mismatch!");
    println!("ROUTE + FULL CYCLE OK");
    Ok(())
}
