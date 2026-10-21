// src/publish.rs
use reqwest::Client;
use serde::Serialize;

#[derive(Serialize)]
struct StoreRequest {
    cid: String,
    shard_index: usize,
    data: String, // hex-encoded
}

/// Отправляет шард на узел по его HTTP-адресу.
pub async fn publish_shard(
    node_url: &str,
    cid: &str,
    shard_index: usize,
    shard_data: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new();
    let req = StoreRequest {
        cid: cid.to_string(),
        shard_index,
        data: hex::encode(shard_data),
    };

    client
        .post(format!("{}/store", node_url))
        .json(&req)
        .send()
        .await?
        .error_for_status()?;

    Ok(())
}
