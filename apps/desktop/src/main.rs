use std::sync::Arc;
use HyperIO as hyperio;

#[derive(Clone, serde::Serialize)]
struct PermissionStatus {
    platform: String,
    is_admin: bool,
    clipboard_ok: bool,
    clipboard_error: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct PeerInfo {
    id: String,
    name: String,
    addr: String,
    state: String,
    caps: u32,
    connected_online: bool,
    discovery_online: bool,
    last_error: Option<String>,
    pending_since_ms: Option<u64>,
    retry_count: u8,
    retry_enabled: bool,
    user_initiated: bool,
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
            connected_online: p.connected_online,
            discovery_online: p.discovery_online,
            last_error: p.last_error,
            pending_since_ms: p.pending_since_ms,
            retry_count: p.retry_count,
            retry_enabled: p.retry_enabled,
            user_initiated: p.user_initiated,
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
fn clear_trust(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.clear_trust(&peer_id);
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

#[tauri::command]
fn check_permissions() -> PermissionStatus {
    let platform = std::env::consts::OS.to_string();
    let is_admin = is_elevated();
    let (clipboard_ok, clipboard_error) = check_clipboard();
    PermissionStatus {
        platform,
        is_admin,
        clipboard_ok,
        clipboard_error,
    }
}

#[tauri::command]
fn relaunch_as_admin() -> Result<(), String> {
    relaunch_as_admin_impl()?;
    // If UAC prompt is accepted, close current instance to avoid duplicates.
    std::process::exit(0);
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
            clear_trust,
            connect_peer,
            set_role,
            check_permissions,
            relaunch_as_admin
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(windows)]
fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: isize = 0;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
fn is_elevated() -> bool {
    false
}

fn check_clipboard() -> (bool, Option<String>) {
    let mut clipboard = match arboard::Clipboard::new() {
        Ok(c) => c,
        Err(e) => return (false, Some(format!("clipboard init failed: {e}"))),
    };
    let original = clipboard.get_text().ok();
    let sentinel = format!(
        "hyperio_perm_check_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    );
    if let Err(e) = clipboard.set_text(sentinel.clone()) {
        return (false, Some(format!("clipboard set failed: {e}")));
    }
    match clipboard.get_text() {
        Ok(text) => {
            let ok = text == sentinel;
            if let Some(prev) = original {
                let _ = clipboard.set_text(prev);
            }
            if ok {
                (true, None)
            } else {
                (false, Some("clipboard readback mismatch".to_string()))
            }
        }
        Err(e) => (false, Some(format!("clipboard read failed: {e}"))),
    }
}

#[cfg(windows)]
fn relaunch_as_admin_impl() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("current_exe failed: {e}"))?
        .to_string_lossy()
        .to_string();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_joined = args.join(" ");

    let verb = to_wide("runas");
    let exe_w = to_wide(&exe);
    let args_w = if args_joined.is_empty() {
        None
    } else {
        Some(to_wide(&args_joined))
    };

    let result = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            exe_w.as_ptr(),
            args_w.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null()),
            std::ptr::null(),
            SW_SHOW,
        )
    };
    if result <= 32 {
        Err(format!("ShellExecuteW failed: {result}"))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn relaunch_as_admin_impl() -> Result<(), String> {
    Err("relaunch_as_admin is only supported on Windows".to_string())
}
