use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use hyperio::net::session::{SessionManager, SessionState};
use hyperio::storage::Storage;

fn temp_storage() -> Storage {
    let mut dir = std::env::temp_dir();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    dir.push(format!("hyperio_test_{stamp}"));
    Storage::new(PathBuf::from(dir))
}

fn manager_with_time(now: Arc<AtomicU64>) -> SessionManager {
    let storage = temp_storage();
    SessionManager::new_with_time(
        "local".into(),
        "local".into(),
        0xf,
        storage,
        Arc::new(move || now.load(Ordering::SeqCst)),
    )
}

fn peer_by_id(manager: &SessionManager, id: &str) -> hyperio::net::session::SessionPeer {
    manager
        .list_peers()
        .into_iter()
        .find(|p| p.peer_id == id)
        .unwrap()
}

#[test]
fn auth_response_approve_clears_pending_state() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now);
    manager.on_discovered(
        "peer-1".into(),
        "Peer".into(),
        "127.0.0.1:51001".parse().unwrap(),
        0xf,
    );

    manager.handle_auth_response("peer-1", true, 0xf, None, None);

    let peer = peer_by_id(&manager, "peer-1");
    assert_eq!(peer.state, SessionState::Approved);
    assert!(peer.last_error.is_none());
    assert_eq!(peer.retry_count, 0);
}

#[test]
fn no_common_caps_sets_error() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now);
    manager.on_discovered(
        "peer-2".into(),
        "Peer".into(),
        "127.0.0.1:51002".parse().unwrap(),
        0xf,
    );

    manager.handle_auth_response(
        "peer-2",
        false,
        0,
        None,
        Some(hyperio::net::protocol::auth_reason::NO_COMMON_CAPS),
    );

    let peer = peer_by_id(&manager, "peer-2");
    assert_eq!(peer.last_error.as_deref(), Some("no_common_caps"));
}

#[test]
fn auth_response_reason_code_maps_to_error() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now);
    manager.on_discovered(
        "peer-3".into(),
        "Peer".into(),
        "127.0.0.1:51003".parse().unwrap(),
        0xf,
    );

    manager.handle_auth_response(
        "peer-3",
        false,
        0,
        None,
        Some(hyperio::net::protocol::auth_reason::NO_COMMON_CAPS),
    );

    let peer = peer_by_id(&manager, "peer-3");
    assert_eq!(peer.last_error.as_deref(), Some("no_common_caps"));
}

#[test]
fn peer_id_by_addr_returns_id_after_discovery() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now);
    let addr = "127.0.0.1:51004".parse().unwrap();
    manager.on_discovered("peer-4".into(), "Peer".into(), addr, 0xf);

    let id = manager.peer_id_by_addr(addr).unwrap();
    assert_eq!(id, "peer-4");
}

#[test]
fn clear_trust_sets_waiting_reconnect_and_disables_retry() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now);
    manager.on_discovered(
        "peer-5".into(),
        "Peer".into(),
        "127.0.0.1:51005".parse().unwrap(),
        0xf,
    );

    manager.clear_trust("peer-5");

    let peer = peer_by_id(&manager, "peer-5");
    assert_eq!(peer.state, SessionState::Discovered);
    assert_eq!(peer.last_error.as_deref(), Some("waiting_reconnect"));
    assert!(!peer.retry_enabled);
    assert!(!peer.user_initiated);
}

#[test]
fn reject_sets_error_string() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now);
    manager.on_discovered(
        "peer-6".into(),
        "Peer".into(),
        "127.0.0.1:51006".parse().unwrap(),
        0xf,
    );

    manager.handle_auth_response("peer-6", false, 0, Some("rejected".into()), None);

    let peer = peer_by_id(&manager, "peer-6");
    assert_eq!(peer.last_error.as_deref(), Some("rejected"));
}

#[test]
fn pending_retry_times_out_to_discovered() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now.clone());
    manager.on_discovered(
        "peer-7".into(),
        "Peer".into(),
        "127.0.0.1:51007".parse().unwrap(),
        0xf,
    );
    manager.set_role(hyperio::net::session::SessionRole::Controller);
    manager.request_connection("peer-7");

    for _ in 0..6 {
        now.fetch_add(3_000, Ordering::SeqCst);
        manager.maintenance_tick();
    }

    let peer = peer_by_id(&manager, "peer-7");
    assert_eq!(peer.state, SessionState::Discovered);
    assert_eq!(peer.last_error.as_deref(), Some("timeout"));
    assert!(!peer.retry_enabled);
}

#[test]
fn discovery_online_expires_separately() {
    let now = Arc::new(AtomicU64::new(0));
    let manager = manager_with_time(now.clone());
    manager.on_discovered(
        "peer-8".into(),
        "Peer".into(),
        "127.0.0.1:51008".parse().unwrap(),
        0xf,
    );

    let peer = peer_by_id(&manager, "peer-8");
    assert!(peer.discovery_online);

    now.fetch_add(7_000, Ordering::SeqCst);
    manager.maintenance_tick();

    let peer = peer_by_id(&manager, "peer-8");
    assert!(!peer.discovery_online);
    assert!(!peer.connected_online);
}
