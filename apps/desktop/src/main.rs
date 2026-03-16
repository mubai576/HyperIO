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
    last_error: Option<String>,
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
            last_error: p.last_error,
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

#[tauri::command]
fn remove_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.remove_peer(&peer_id);
}

#[tauri::command]
fn connect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.request_connection(&peer_id);
}

#[tauri::command]
fn set_role(state: tauri::State<Arc<hyperio::AppState>>, role: String) -> Result<(), String> {
    let role = match role.to_lowercase().as_str() {
        "controller" => hyperio::net::session::SessionRole::Controller,
        "controlled" => hyperio::net::session::SessionRole::Controlled,
        _ => return Err("invalid role".to_string()),
    };
    state.set_role(role);
    Ok(())
}

fn main() {
    let app_state = Arc::new(hyperio::start_backend());
    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            set_pair_code,
            list_peers,
            allow_peer,
            deny_peer,
            remove_peer,
            connect_peer,
            set_role
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
