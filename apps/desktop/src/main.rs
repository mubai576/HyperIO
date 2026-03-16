use std::sync::Arc;
use HyperIO as hyperio;

#[derive(Clone, serde::Serialize)]
struct PeerInfo {
    id: String,
    name: String,
    addr: String,
    state: String,
    caps: u32,
    online: bool,
}

#[tauri::command]
fn set_pair_code(state: tauri::State<Arc<hyperio::AppState>>, code: String) -> Result<(), String> {
    state
        .set_pair_code(&code)
        .map_err(|e: &str| e.to_string())
}

#[tauri::command]
fn list_peers(state: tauri::State<Arc<hyperio::AppState>>) -> Vec<PeerInfo> {
    state
        .peers()
        .into_iter()
        .map(|p| PeerInfo {
            id: p.id,
            name: p.name,
            addr: p.addr,
            state: p.state,
            caps: p.caps,
            online: p.online,
        })
        .collect()
}

#[tauri::command]
fn allow_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.allow_peer(&peer_id);
}

#[tauri::command]
fn deny_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.deny_peer(&peer_id);
}

fn main() {
    let app_state = Arc::new(hyperio::start_backend());
    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            set_pair_code,
            list_peers,
            allow_peer,
            deny_peer
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
