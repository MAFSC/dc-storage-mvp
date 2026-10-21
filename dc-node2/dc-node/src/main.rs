use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct AppState {
    storage: Arc<Mutex<HashMap<(String, usize), String>>>,
}

#[derive(Deserialize)]
struct StoreRequest { cid: String, shard_index: usize, data: String }
#[derive(Serialize)]
struct ShardResponse { data: String }

#[derive(Deserialize)]
struct ChallengeRequest { cid: String, shard_index: usize }
#[derive(Serialize)]
struct ChallengeResponse { cid: String, shard_index: usize, merkle_root: String, exists: bool }

async fn store(State(s): State<AppState>, Json(req): Json<StoreRequest>) -> Json<&'static str> {
    s.storage.lock().unwrap().insert((req.cid, req.shard_index), req.data);
    Json("stored")
}

async fn fetch(State(s): State<AppState>, Path((cid, idx)): Path<(String, usize)>)
    -> Result<Json<ShardResponse>, String> {
    match s.storage.lock().unwrap().get(&(cid, idx)) {
        Some(d) => Ok(Json(ShardResponse { data: d.clone() })),
        None => Err("not found".into()),
    }
}

async fn challenge(State(s): State<AppState>, Json(req): Json<ChallengeRequest>)
    -> Result<Json<ChallengeResponse>, String> {
    let db = s.storage.lock().unwrap();
    match db.get(&(req.cid.clone(), req.shard_index)) {
        Some(hex_data) => {
            let data = hex::decode(hex_data).map_err(|e| e.to_string())?;
            let mut h = Sha256::new();
            h.update(&data);
            Ok(Json(ChallengeResponse {
                cid: req.cid,
                shard_index: req.shard_index,
                merkle_root: hex::encode(h.finalize()),
                exists: true,
            }))
        }
        None => Ok(Json(ChallengeResponse {
            cid: req.cid,
            shard_index: req.shard_index,
            merkle_root: String::new(),
            exists: false,
        })),
    }
}

#[tokio::main]
async fn main() {
    let state = AppState { storage: Arc::new(Mutex::new(HashMap::new())) };
    let app = Router::new()
        .route("/store", post(store))
        .route("/shard/:cid/:idx", get(fetch))
        .route("/challenge", post(challenge))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:4001").await.unwrap();
    println!("Node running on http://0.0.0.0:4001");
    axum::serve(listener, app).await.unwrap();
}
