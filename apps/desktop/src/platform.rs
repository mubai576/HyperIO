#[cfg(windows)]
pub(crate) fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("open path failed: {e}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("open path failed: {e}"))?;
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("open path failed: {e}"))?;
    Ok(())
}

#[cfg(windows)]
pub(crate) fn set_launch_on_boot_impl(command: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegSetValueExW,
    };

    fn to_wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("HyperIO");
    let data = to_wide(command);

    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if status != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW failed: {status}"));
        }

        let set_status = RegSetValueExW(
            key,
            value_name.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            (data.len() * std::mem::size_of::<u16>()) as u32,
        );
        RegCloseKey(key);
        if set_status != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed: {set_status}"));
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn set_launch_on_boot_impl(_command: &str) -> Result<(), String> {
    Err("launch_on_boot is only supported on Windows".to_string())
}

#[cfg(windows)]
pub(crate) fn clear_launch_on_boot_impl() -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };

    fn to_wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("HyperIO");

    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut key);
        if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
            return Ok(());
        }
        if status != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed: {status}"));
        }

        let delete_status = RegDeleteValueW(key, value_name.as_ptr());
        RegCloseKey(key);
        if delete_status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if delete_status != ERROR_SUCCESS {
            return Err(format!("RegDeleteValueW failed: {delete_status}"));
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn clear_launch_on_boot_impl() -> Result<(), String> {
    Err("launch_on_boot is only supported on Windows".to_string())
}

#[cfg(windows)]
pub(crate) fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: *mut std::ffi::c_void = std::ptr::null_mut();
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
pub(crate) fn is_elevated() -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn list_streamable_windows() -> Vec<hyperio::StreamableWindowInfo> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, QueryFullProcessImageNameW};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetShellWindow, GetWindowLongW, GetWindowRect,
        GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindowVisible, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        let windows = unsafe { &mut *(lparam as *mut Vec<hyperio::StreamableWindowInfo>) };

        if unsafe { IsWindowVisible(hwnd) } == 0 || hwnd == unsafe { GetShellWindow() } {
            return 1;
        }

        let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        if (style & WS_EX_TOOLWINDOW) != 0 {
            return 1;
        }

        let title_len = unsafe { GetWindowTextLengthW(hwnd) };
        if title_len <= 0 {
            return 1;
        }

        let mut title_buf = vec![0u16; title_len as usize + 1];
        let copied =
            unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
        if copied <= 0 {
            return 1;
        }
        let title = std::ffi::OsString::from_wide(&title_buf[..copied as usize])
            .to_string_lossy()
            .trim()
            .to_string();
        if title.is_empty() {
            return 1;
        }

        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return 1;
        }
        let width = rect.right.saturating_sub(rect.left);
        let height = rect.bottom.saturating_sub(rect.top);
        if width <= 0 || height <= 0 {
            return 1;
        }

        let mut process_id = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
        if process_id == 0 || process_id == unsafe { GetCurrentProcessId() } {
            return 1;
        }

        let app_name =
            unsafe { process_name_from_pid(process_id) }.unwrap_or_else(|| "Unknown".to_string());
        windows.push(hyperio::StreamableWindowInfo {
            window_id: format!("hwnd:{}", hwnd as usize),
            title,
            app_name,
            process_id,
            x: rect.left,
            y: rect.top,
            width: width as u32,
            height: height as u32,
            minimized: unsafe { IsIconic(hwnd) } != 0,
        });

        1
    }

    unsafe fn process_name_from_pid(process_id: u32) -> Option<String> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
        if handle.is_null() {
            return None;
        }
        let mut size = 260u32;
        let mut buffer = vec![0u16; size as usize];
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) };
        unsafe { CloseHandle(handle) };
        if ok == 0 || size == 0 {
            return None;
        }
        let full =
            std::ffi::OsString::from_wide(&buffer[..size as usize]).to_string_lossy().to_string();
        std::path::Path::new(&full).file_stem().map(|name| name.to_string_lossy().to_string())
    }

    let mut windows = Vec::new();
    unsafe {
        EnumWindows(Some(enum_windows_proc), &mut windows as *mut _ as isize);
    }
    windows.sort_by(|a: &hyperio::StreamableWindowInfo, b: &hyperio::StreamableWindowInfo| {
        a.title.to_lowercase().cmp(&b.title.to_lowercase())
    });
    windows
}

#[cfg(not(windows))]
pub(crate) fn list_streamable_windows() -> Vec<hyperio::StreamableWindowInfo> {
    Vec::new()
}

#[cfg(windows)]
fn parse_window_handle(window_id: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    let value = window_id.strip_prefix("hwnd:")?.parse::<usize>().ok()?;
    Some(value as windows_sys::Win32::Foundation::HWND)
}

#[cfg(not(windows))]
fn parse_window_handle(_window_id: &str) -> Option<isize> {
    None
}

pub(crate) fn spawn_window_stream_stub(session_id: String, window_id: String) {
    std::thread::spawn(move || {
        let _ = hyperio::stream::mark_window_streaming(&session_id);
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let Some(runtime) = hyperio::stream::get_window_stream_runtime(&session_id) else {
                return;
            };
            if runtime.state == hyperio::stream::WindowStreamState::Stopped
                || runtime.state == hyperio::stream::WindowStreamState::Failed
            {
                return;
            }
            #[cfg(windows)]
            {
                use windows_sys::Win32::Foundation::RECT;
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    GetWindowRect, IsIconic, IsWindow, IsWindowVisible,
                };

                let Some(hwnd) = parse_window_handle(&window_id) else {
                    let _ = hyperio::stream::fail_window_stream(
                        &session_id,
                        "invalid_window_handle".to_string(),
                    );
                    return;
                };

                if unsafe { IsWindow(hwnd) } == 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
                    let _ = hyperio::stream::fail_window_stream(
                        &session_id,
                        "window_unavailable".to_string(),
                    );
                    return;
                }

                let mut rect = RECT::default();
                if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
                    let width = rect.right.saturating_sub(rect.left).max(0) as u32;
                    let height = rect.bottom.saturating_sub(rect.top).max(0) as u32;
                    let _ = hyperio::stream::update_window_source(
                        &session_id,
                        rect.left,
                        rect.top,
                        width,
                        height,
                        unsafe { IsIconic(hwnd) } != 0,
                    );
                }
            }
            let _ = hyperio::stream::record_stub_frame(&session_id);
        }
    });
}

pub(crate) fn check_clipboard() -> (bool, Option<String>) {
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
            if ok { (true, None) } else { (false, Some("clipboard readback mismatch".to_string())) }
        }
        Err(e) => (false, Some(format!("clipboard read failed: {e}"))),
    }
}

#[cfg(windows)]
pub(crate) fn relaunch_as_admin_impl() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("current_exe failed: {e}"))?
        .to_string_lossy()
        .to_string();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_joined = args.join(" ");

    let verb = to_wide("runas");
    let exe_w = to_wide(&exe);
    let args_w = if args_joined.is_empty() { None } else { Some(to_wide(&args_joined)) };

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            exe_w.as_ptr(),
            args_w.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null()),
            std::ptr::null(),
            SW_SHOW,
        )
    };
    if (result as isize) <= 32 {
        Err(format!("ShellExecuteW failed: {:?}", result))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) fn relaunch_as_admin_impl() -> Result<(), String> {
    Err("relaunch_as_admin is only supported on Windows".to_string())
}
use HyperIO as hyperio;
