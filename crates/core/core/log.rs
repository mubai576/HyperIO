use std::sync::Mutex;

pub static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn should_echo_stderr() -> bool {
    cfg!(debug_assertions)
        || std::env::var("HYPERIO_STDERR_LOG")
            .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "True"))
            .unwrap_or(false)
}

pub fn append_console_log_line(line: &str) {
    let path = std::path::PathBuf::from("data").join("console.log");
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let _ = writeln!(file, "{line}");
    }
}

#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => {{
        let _g = $crate::core::log::LOG_LOCK.lock();
        let ts = chrono::Local::now().format("%Y-%H-%d %H:%M:%S%.3f");
        let line = format!("{} {}", ts, format!($($arg)*));
        if $crate::core::log::should_echo_stderr() {
            use std::io::Write;
            let mut err = std::io::stderr();
            let _ = writeln!(err, "{line}");
        }
        $crate::core::log::append_console_log_line(&line);
    }};
}
