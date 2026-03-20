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
