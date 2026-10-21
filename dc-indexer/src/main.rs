use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct AppState { db: Arc<Mutex<Connection>> }

#[derive(Deserialize)]
struct RegisterRequest { cid: String, shard_index: usize, node_url: String }
#[derive(Serialize)]
struct LookupResponse { cid: String, shard_index: usize, nodes: Vec<String> }

async fn register(State(s): State<AppState>, Json(req): Json<RegisterRequest>)
    -> Result<Json<&'static str>, String> {
    s.db.lock().unwrap().execute(
        "INSERT OR REPLACE INTO shards (cid, shard_index, node_url) VALUES (?1, ?2, ?3)",
        params![req.cid, req.shard_index as i64, req.node_url],
    ).map_err(|e| e.to_string())?;
    Ok(Json("registered"))
}

async fn lookup(State(s): State<AppState>, Path((cid, idx)): Path<(String, usize)>)
    -> Result<Json<LookupResponse>, String> {
    let db = s.db.lock().unwrap();
    let mut stmt = db.prepare("SELECT node_url FROM shards WHERE cid=?1 AND shard_index=?2")
        .map_err(|e| e.to_string())?;
    let nodes: Vec<String> = stmt.query_map(params![cid, idx as i64], |r| r.get(0))
        .map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    Ok(Json(LookupResponse { cid, shard_index: idx, nodes }))
}

async fn post_checker(state: AppState) {
    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(60)).await;
        let rows: Vec<(String, i64, String)> = {
            let db = state.db.lock().unwrap();
            let mut stmt = db.prepare("SELECT cid, shard_index, node_url FROM shards").unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap()
                .filter_map(Result::ok).collect()
        };
        for (cid, idx, node_url) in rows {
            let client = reqwest::Client::new();
            let resp = client.post(format!("{}/challenge", node_url))
                .json(&serde_json::json!({"cid": cid, "shard_index": idx}))
                .send().await;
            match resp {
                Ok(r) if r.status().is_success() => {
                    let body: serde_json::Value = r.json().await.unwrap_or_default();
                    let ok = body.get("exists").and_then(|v| v.as_bool()).unwrap_or(false);
                    println!("PoSt {}: cid={} shard={} node={}", if ok {"OK"} else {"MISSING"}, cid, idx, node_url);
                }
                _ => println!("PoSt FAILED: cid={} shard={} node={}", cid, idx, node_url),
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let db = Connection::open("indexer.db").expect("open db");
    db.execute("CREATE TABLE IF NOT EXISTS shards (cid TEXT, shard_index INTEGER, node_url TEXT, PRIMARY KEY(cid, shard_index, node_url))", []).unwrap();
    let state = AppState { db: Arc::new(Mutex::new(db)) };

    let checker_state = state.clone();
    tokio::spawn(async move { post_checker(checker_state).await });

    let app = Router::new()
        .route("/register", post(register))
        .route("/lookup/:cid/:idx", get(lookup))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Indexer running on http://0.0.0.0:3000");
    axum::serve(listener, app).await.unwrap();
}
