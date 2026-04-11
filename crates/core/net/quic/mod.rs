use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

use quinn::{Connection, Endpoint};

#[derive(Clone, Debug)]
pub struct QuicConfig {
    pub listen_port: u16,
}

#[derive(Clone, Debug)]
pub struct QuicPeer {
    pub peer_id: String,
    pub peer_name: String,
    pub addr: SocketAddr,
}

struct QuicRuntime {
    endpoint: Endpoint,
    connections: Arc<RwLock<HashMap<SocketAddr, Connection>>>,
    fingerprints: Arc<RwLock<HashMap<SocketAddr, String>>>,
    handle: tokio::runtime::Handle,
    _runtime: tokio::runtime::Runtime,
    sessions: Arc<crate::net::session::SessionManager>,
}

static RUNTIME: OnceLock<QuicRuntime> = OnceLock::new();

pub fn init(config: QuicConfig, sessions: Arc<crate::net::session::SessionManager>) {
    let runtime =
        match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
            Ok(rt) => rt,
            Err(e) => {
                crate::logln!("[quic] warn: tokio runtime failed: {e}");
                return;
            }
        };
    let _guard = runtime.enter();

    let (endpoint, connections, fingerprints) = match build_endpoint(config.listen_port) {
        Ok(v) => v,
        Err(e) => {
            crate::logln!("[quic] warn: init failed: {e}");
            return;
        }
    };

    let connections = Arc::new(RwLock::new(connections));
    let fingerprints = Arc::new(RwLock::new(fingerprints));
    let handle = runtime.handle().clone();
    if RUNTIME
        .set(QuicRuntime {
            endpoint: endpoint.clone(),
            connections: connections.clone(),
            fingerprints: fingerprints.clone(),
            handle,
            _runtime: runtime,
            sessions: sessions.clone(),
        })
        .is_err()
    {
        crate::logln!("[quic] warn: runtime already initialized");
        return;
    }

    crate::logln!("[quic] init listen_port={}", config.listen_port);

    RUNTIME.get().unwrap().handle.spawn(async move {
        accept_loop(endpoint, connections, fingerprints, sessions).await;
    });
}

pub fn fingerprint_by_addr(addr: SocketAddr) -> Option<String> {
    RUNTIME.get().and_then(|rt| rt.fingerprints.read().ok()?.get(&addr).cloned())
}

pub fn send_handshake(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "handshake");
}

pub fn send_auth_request(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "auth_request");
}

pub fn send_auth_response(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "auth_response");
}

pub fn send_heartbeat(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "heartbeat");
}

pub fn send_clipboard(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "clipboard");
}

pub fn send_input(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "input");
}

pub fn send_window_stream(peer: &QuicPeer, bytes: &[u8]) {
    send_message(peer, bytes, "window_stream");
}

pub fn disconnect_by_addr(addr: SocketAddr) {
    if let Some(rt) = RUNTIME.get() {
        if let Ok(map) = rt.connections.read()
            && let Some(conn) = map.get(&addr)
        {
            conn.close(0u32.into(), b"manual_disconnect");
        }
        drop_connection(&rt.connections, &rt.fingerprints, addr);
    }
}

fn send_message(peer: &QuicPeer, bytes: &[u8], label: &str) {
    let Some(rt) = RUNTIME.get() else {
        crate::logln!("[quic] warn: send without init");
        return;
    };

    let peer = peer.clone();
    let data = bytes.to_vec();
    let connections = rt.connections.clone();
    let endpoint = rt.endpoint.clone();
    let fingerprints = rt.fingerprints.clone();
    let sessions = rt.sessions.clone();
    let label = label.to_string();
    let handle = rt.handle.clone();
    let connect_handle = handle.clone();

    connect_handle.spawn(async move {
        if label == "heartbeat" && !has_connection(&connections, peer.addr) {
            return;
        }
        let conn = match get_or_connect(
            &endpoint,
            &connections,
            &fingerprints,
            &sessions,
            &handle,
            &peer.addr,
        )
        .await
        {
            Ok(c) => c,
            Err(e) => {
                crate::logln!("[quic] warn: connect failed: {e}");
                return;
            }
        };
        if let Err(e) = send_stream(&conn, &data).await {
            crate::logln!("[quic] warn: send {label} failed: {e}");
            drop_connection(&connections, &fingerprints, peer.addr);
        } else {
            crate::logln!(
                "[quic] send {label} -> peer={} name={} addr={} bytes={}",
                peer.peer_id,
                peer.peer_name,
                peer.addr,
                data.len()
            );
        }
    });
}

fn has_connection(
    connections: &Arc<RwLock<HashMap<SocketAddr, Connection>>>,
    addr: SocketAddr,
) -> bool {
    connections.read().ok().map(|m| m.contains_key(&addr)).unwrap_or(false)
}

async fn accept_loop(
    endpoint: Endpoint,
    connections: Arc<RwLock<HashMap<SocketAddr, Connection>>>,
    fingerprints: Arc<RwLock<HashMap<SocketAddr, String>>>,
    sessions: Arc<crate::net::session::SessionManager>,
) {
    loop {
        let Some(connecting) = endpoint.accept().await else {
            break;
        };
        let connections = connections.clone();
        let fingerprints = fingerprints.clone();
        let sessions = sessions.clone();
        tokio::spawn(async move {
            match connecting.await {
                Ok(conn) => {
                    let addr = conn.remote_address();
                    if let Some(fp) = fingerprint_from_conn(&conn) {
                        if let Some(peer_id) = sessions.peer_id_by_addr(addr)
                            && !sessions.is_fingerprint_allowed(&peer_id, &fp)
                        {
                            crate::logln!(
                                "[quic] warn: fingerprint mismatch peer={} addr={}",
                                peer_id,
                                addr
                            );
                            sessions.set_peer_error(&peer_id, "fingerprint mismatch".to_string());
                            conn.close(0u32.into(), b"fingerprint mismatch");
                            return;
                        }
                        if let Ok(mut map) = fingerprints.write() {
                            map.insert(addr, fp);
                        }
                    }
                    if let Ok(mut map) = connections.write() {
                        map.insert(addr, conn.clone());
                    }
                    crate::logln!("[quic] connected <- {}", addr);
                    recv_loop(conn, sessions, connections.clone(), fingerprints.clone()).await;
                }
                Err(e) => {
                    crate::logln!("[quic] warn: accept failed: {e}");
                }
            }
        });
    }
}

async fn recv_loop(
    conn: Connection,
    sessions: Arc<crate::net::session::SessionManager>,
    connections: Arc<RwLock<HashMap<SocketAddr, Connection>>>,
    fingerprints: Arc<RwLock<HashMap<SocketAddr, String>>>,
) {
    let addr = conn.remote_address();
    loop {
        let stream = conn.accept_uni().await;
        let mut recv = match stream {
            Ok(s) => s,
            Err(_) => break,
        };
        let msg = match read_stream(&mut recv).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        let addr = conn.remote_address();
        handle_packet(&msg, addr, &sessions);
    }
    drop_connection(&connections, &fingerprints, addr);
}

fn handle_packet(bytes: &[u8], src: SocketAddr, sessions: &crate::net::session::SessionManager) {
    use crate::net::protocol::{self, Message};

    let (codec, env) = match protocol::decode_envelope_auto(bytes) {
        Some(v) => v,
        None => return,
    };
    match protocol::decode_message_auto(codec, &env.payload) {
        Some(Message::Handshake(payload)) => {
            if !verify_fingerprint(&payload.device_id, src, sessions) {
                return;
            }
            sessions.on_handshake_received(payload, src);
        }
        Some(Message::AuthRequest(payload)) => {
            if !verify_fingerprint(&payload.requester_id, src, sessions) {
                return;
            }
            sessions.on_auth_request_received(payload, src);
        }
        Some(Message::AuthResponse(payload)) => {
            let peer_id = sessions.peer_id_by_addr(src).or_else(|| payload.responder_id.clone());
            if let Some(peer_id) = peer_id {
                if !verify_fingerprint(&peer_id, src, sessions) {
                    return;
                }
                sessions.on_auth_response_received(payload, &peer_id);
            } else {
                crate::logln!("[quic] warn: auth_response from unknown addr {}", src);
            }
        }
        Some(Message::Heartbeat(payload)) => {
            sessions.on_heartbeat_received(payload, src);
        }
        Some(Message::Input(payload)) => {
            sessions.on_input_received(payload);
        }
        Some(Message::ClipboardText(payload)) => {
            sessions.on_clipboard_received(payload);
        }
        Some(Message::WindowStreamSurface(payload)) => {
            sessions.on_window_stream_surface_received(payload);
        }
        Some(Message::WindowStreamClose(payload)) => {
            sessions.on_window_stream_close_received(payload);
        }
        Some(Message::WindowStreamStartV2(payload)) => {
            sessions.on_window_stream_start_v2_received(payload);
        }
        Some(Message::WindowStreamFrameV2(payload)) => {
            sessions.on_window_stream_frame_v2_received(payload);
        }
        Some(Message::WindowStreamReconfigureV2(payload)) => {
            sessions.on_window_stream_reconfigure_v2_received(payload);
        }
        Some(Message::WindowStreamStatsV2(payload)) => {
            sessions.on_window_stream_stats_v2_received(payload);
        }
        _ => {}
    }
}

fn verify_fingerprint(
    peer_id: &str,
    addr: SocketAddr,
    sessions: &crate::net::session::SessionManager,
) -> bool {
    let Some(rt) = RUNTIME.get() else {
        return true;
    };
    let fingerprint = rt.fingerprints.read().ok().and_then(|m| m.get(&addr).cloned());
    let Some(fingerprint) = fingerprint else {
        return true;
    };
    if sessions.is_fingerprint_allowed(peer_id, &fingerprint) {
        return true;
    }
    crate::logln!("[quic] warn: fingerprint mismatch peer={} addr={}", peer_id, addr);
    sessions.set_peer_error(peer_id, "fingerprint mismatch".to_string());
    if let Ok(map) = rt.connections.read()
        && let Some(conn) = map.get(&addr)
    {
        conn.close(0u32.into(), b"fingerprint mismatch");
    }
    drop_connection(&rt.connections, &rt.fingerprints, addr);
    false
}

async fn send_stream(conn: &Connection, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let mut send = conn.open_uni().await?;
    let len = bytes.len() as u32;
    send.write_all(&len.to_be_bytes()).await?;
    send.write_all(bytes).await?;
    send.finish().await?;
    Ok(())
}

async fn read_stream(recv: &mut quinn::RecvStream) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut len_buf = [0u8; 4];
    recv.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await?;
    Ok(buf)
}

async fn get_or_connect(
    endpoint: &Endpoint,
    connections: &Arc<RwLock<HashMap<SocketAddr, Connection>>>,
    fingerprints: &Arc<RwLock<HashMap<SocketAddr, String>>>,
    sessions: &Arc<crate::net::session::SessionManager>,
    handle: &tokio::runtime::Handle,
    addr: &SocketAddr,
) -> Result<Connection, Box<dyn std::error::Error>> {
    if let Ok(map) = connections.read()
        && let Some(conn) = map.get(addr)
    {
        return Ok(conn.clone());
    }
    let connecting = endpoint.connect(*addr, "hyperio.local")?;
    let conn = connecting.await?;
    if let Some(fp) = fingerprint_from_conn(&conn)
        && let Ok(mut map) = fingerprints.write()
    {
        map.insert(*addr, fp);
    }
    if let Ok(mut map) = connections.write() {
        map.insert(*addr, conn.clone());
    }
    crate::logln!("[quic] connected -> {}", addr);
    spawn_recv_loop(conn.clone(), sessions.clone(), handle.clone());
    Ok(conn)
}

fn spawn_recv_loop(
    conn: Connection,
    sessions: Arc<crate::net::session::SessionManager>,
    handle: tokio::runtime::Handle,
) {
    let connections = RUNTIME.get().unwrap().connections.clone();
    let fingerprints = RUNTIME.get().unwrap().fingerprints.clone();
    handle.spawn(async move {
        recv_loop(conn, sessions, connections, fingerprints).await;
    });
}

fn drop_connection(
    connections: &Arc<RwLock<HashMap<SocketAddr, Connection>>>,
    fingerprints: &Arc<RwLock<HashMap<SocketAddr, String>>>,
    addr: SocketAddr,
) {
    if let Ok(mut map) = connections.write() {
        map.remove(&addr);
    }
    if let Ok(mut map) = fingerprints.write() {
        map.remove(&addr);
    }
    crate::logln!("[quic] drop connection -> {}", addr);
}

fn build_endpoint(
    listen_port: u16,
) -> Result<(Endpoint, HashMap<SocketAddr, Connection>, HashMap<SocketAddr, String>), String> {
    let certs_dir = PathBuf::from("data").join("certs");
    let (cert_chain, key) =
        load_or_create_cert(&certs_dir).map_err(|e| format!("cert load/create failed: {e}"))?;

    let mut server_crypto = rustls::ServerConfig::builder()
        .with_safe_defaults()
        .with_client_cert_verifier(Arc::new(AcceptAnyClientCert))
        .with_single_cert(cert_chain.clone(), key.clone())
        .map_err(|e| format!("server config: {e}"))?;
    server_crypto.alpn_protocols = vec![b"hyperio".to_vec()];
    let mut server_config = quinn::ServerConfig::with_crypto(Arc::new(server_crypto));
    let mut transport = quinn::TransportConfig::default();
    transport.max_concurrent_uni_streams(64u32.into());
    server_config.transport = Arc::new(transport);

    let mut client_crypto = rustls::ClientConfig::builder()
        .with_safe_defaults()
        .with_custom_certificate_verifier(Arc::new(AcceptAnyServerCert))
        .with_client_auth_cert(cert_chain, key)
        .map_err(|e| format!("client config: {e}"))?;
    client_crypto.alpn_protocols = vec![b"hyperio".to_vec()];
    let client_config = quinn::ClientConfig::new(Arc::new(client_crypto));

    let mut endpoint = Endpoint::server(server_config, ([0, 0, 0, 0], listen_port).into())
        .map_err(|e| format!("bind: {e}"))?;
    endpoint.set_default_client_config(client_config);

    Ok((endpoint, HashMap::new(), HashMap::new()))
}

fn load_or_create_cert(
    dir: &PathBuf,
) -> Result<(Vec<rustls::Certificate>, rustls::PrivateKey), String> {
    let cert_path = dir.join("device_cert.pem");
    let key_path = dir.join("device_key.pem");

    if cert_path.exists() && key_path.exists() {
        let cert_data = std::fs::read(&cert_path).map_err(|e| e.to_string())?;
        let key_data = std::fs::read(&key_path).map_err(|e| e.to_string())?;
        let mut cert_reader = std::io::Cursor::new(cert_data);
        let mut key_reader = std::io::Cursor::new(key_data);
        let certs = rustls_pemfile::certs(&mut cert_reader)
            .map_err(|_| "read certs failed".to_string())?
            .into_iter()
            .map(rustls::Certificate)
            .collect();
        let mut keys = rustls_pemfile::pkcs8_private_keys(&mut key_reader)
            .map_err(|_| "read key failed".to_string())?;
        if keys.is_empty() {
            return Err("no private key".to_string());
        }
        return Ok((certs, rustls::PrivateKey(keys.remove(0))));
    }

    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut params = rcgen::CertificateParams::default();
    params.alg = &rcgen::PKCS_ECDSA_P256_SHA256;
    params.subject_alt_names = vec![];
    let cert = rcgen::Certificate::from_params(params).map_err(|e| e.to_string())?;
    let cert_pem = cert.serialize_pem().map_err(|e| e.to_string())?;
    let key_pem = cert.serialize_private_key_pem();
    std::fs::write(&cert_path, cert_pem).map_err(|e| e.to_string())?;
    std::fs::write(&key_path, key_pem).map_err(|e| e.to_string())?;

    load_or_create_cert(dir)
}

fn fingerprint_from_conn(conn: &Connection) -> Option<String> {
    use sha2::{Digest, Sha256};
    let peer = conn.peer_identity()?;
    let certs = peer.downcast_ref::<Vec<rustls::Certificate>>()?.first().map(|c| c.0.clone())?;
    let mut hasher = Sha256::new();
    hasher.update(&certs);
    Some(hex::encode(hasher.finalize()))
}

#[derive(Debug)]
struct AcceptAnyServerCert;

impl rustls::client::ServerCertVerifier for AcceptAnyServerCert {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::Certificate,
        _intermediates: &[rustls::Certificate],
        _server_name: &rustls::ServerName,
        _scts: &mut dyn Iterator<Item = &[u8]>,
        _ocsp_response: &[u8],
        _now: std::time::SystemTime,
    ) -> Result<rustls::client::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::ServerCertVerified::assertion())
    }
}

#[derive(Debug)]
struct AcceptAnyClientCert;

impl rustls::server::ClientCertVerifier for AcceptAnyClientCert {
    fn client_auth_root_subjects(&self) -> &[rustls::DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _end_entity: &rustls::Certificate,
        _intermediates: &[rustls::Certificate],
        _now: std::time::SystemTime,
    ) -> Result<rustls::server::ClientCertVerified, rustls::Error> {
        Ok(rustls::server::ClientCertVerified::assertion())
    }
}
