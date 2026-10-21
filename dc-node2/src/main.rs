use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct AppState {
    storage: Arc<Mutex<HashMap<(String, usize), String>>>,
}

#[derive(Deserialize)]
struct StoreRequest {
    cid: String,
    shard_index: usize,
    data: String,
}

#[derive(Serialize)]
struct ShardResponse {
    data: String,
}

async fn store(
    State(state): State<AppState>,
    Json(req): Json<StoreRequest>,
) -> Json<&'static str> {
    let mut db = state.storage.lock().unwrap();
    db.insert((req.cid, req.shard_index), req.data);
    Json("stored")
}

async fn fetch(
    State(state): State<AppState>,
    Path((cid, shard_index)): Path<(String, usize)>,
) -> Result<Json<ShardResponse>, String> {
    let db = state.storage.lock().unwrap();
    match db.get(&(cid, shard_index)) {
        Some(data) => Ok(Json(ShardResponse { data: data.clone() })),
        None => Err("not found".to_string()),
    }
}

#[tokio::main]
async fn main() {
    let state = AppState {
        storage: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/store", post(store))
        .route("/shard/:cid/:shard_index", get(fetch))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:4002").await.unwrap();
    println!("Node running on http://0.0.0.0:4002");
    axum::serve(listener, app).await.unwrap();
}
