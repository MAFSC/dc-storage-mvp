// src/retrieve.rs
use reqwest::Client;
use serde::Deserialize;

#[derive(Deserialize)]
struct ShardResponse {
    data: String, // hex-encoded
}

/// Запрашивает шард у узла.
pub async fn fetch_shard(
    node_url: &str,
    cid: &str,
    shard_index: usize,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let client = Client::new();
    let resp: ShardResponse = client
        .get(format!("{}/shard/{}/{}", node_url, cid, shard_index))
        .send()
        .await?
        .json()
        .await?;

    Ok(hex::decode(&resp.data)?)
}
