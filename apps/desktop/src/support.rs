#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct StartupSettings {
    pub(crate) run_as_admin: bool,
    pub(crate) launch_on_boot: bool,
    pub(crate) silent_start: bool,
}

impl StartupSettings {
    pub(crate) fn load() -> Self {
        Self::load_from_path(&startup_settings_path())
    }

    pub(crate) fn load_from_path(path: &std::path::Path) -> Self {
        let data = std::fs::read_to_string(path).unwrap_or_default();
        if data.trim().is_empty() {
            return Self::default();
        }
        serde_json::from_str(&data).unwrap_or_default()
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        self.save_to_path(&startup_settings_path())
    }

    pub(crate) fn save_to_path(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create settings dir failed: {e}"))?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize settings failed: {e}"))?;
        std::fs::write(path, data).map_err(|e| format!("write settings failed: {e}"))
    }
}

pub(crate) fn startup_settings_path() -> std::path::PathBuf {
    std::path::PathBuf::from("data").join("settings.json")
}

pub(crate) fn data_dir_path() -> std::path::PathBuf {
    std::path::PathBuf::from("data")
}

pub(crate) fn ui_store_path() -> std::path::PathBuf {
    data_dir_path().join("ui_store.json")
}

pub(crate) fn console_log_path() -> std::path::PathBuf {
    data_dir_path().join("console.log")
}

pub(crate) fn startup_command_line(settings: &StartupSettings) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    Ok(startup_command_line_for_path(&exe, settings))
}

pub(crate) fn startup_command_line_for_path(
    exe: &std::path::Path,
    settings: &StartupSettings,
) -> String {
    let mut command = format!("\"{}\"", exe.to_string_lossy());
    if settings.silent_start {
        command.push_str(" --silent");
    }
    command
}

pub(crate) fn trim_console_logs(content: &str, limit: Option<usize>) -> String {
    let limit = limit.unwrap_or(300).clamp(1, 300);
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(limit);
    lines[start..].join("\n")
}

pub(crate) fn read_console_logs_from_path(path: &std::path::Path, limit: Option<usize>) -> String {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    trim_console_logs(&content, limit)
}

pub(crate) fn clear_console_logs_at_path(path: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create log dir failed: {e}"))?;
    }
    std::fs::write(path, "").map_err(|e| format!("clear log failed: {e}"))
}

pub(crate) fn log_open_target(
    log_path: &std::path::Path,
    data_dir: &std::path::Path,
) -> std::path::PathBuf {
    if log_path.exists() { log_path.to_path_buf() } else { data_dir.to_path_buf() }
}

#[cfg(test)]
mod tests {
    use super::{
        StartupSettings, clear_console_logs_at_path, log_open_target, read_console_logs_from_path,
        startup_command_line_for_path, trim_console_logs,
    };

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        path.push(format!("hyperio_desktop_test_{name}_{stamp}"));
        path
    }

    #[test]
    fn startup_settings_roundtrip_uses_json_file() {
        let path = temp_path("settings").join("settings.json");
        let settings =
            StartupSettings { run_as_admin: true, launch_on_boot: true, silent_start: false };

        settings.save_to_path(&path).unwrap();
        let loaded = StartupSettings::load_from_path(&path);

        assert!(loaded.run_as_admin);
        assert!(loaded.launch_on_boot);
        assert!(!loaded.silent_start);
    }

    #[test]
    fn startup_settings_save_creates_parent_directory() {
        let path = temp_path("mkdir").join("nested").join("settings.json");
        let settings =
            StartupSettings { run_as_admin: false, launch_on_boot: true, silent_start: true };

        settings.save_to_path(&path).unwrap();

        assert!(path.exists());
    }

    #[test]
    fn startup_settings_load_defaults_on_invalid_json() {
        let path = temp_path("invalid").join("settings.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not-json").unwrap();

        let loaded = StartupSettings::load_from_path(&path);

        assert!(!loaded.run_as_admin);
        assert!(!loaded.launch_on_boot);
        assert!(!loaded.silent_start);
    }

    #[test]
    fn startup_command_line_appends_silent_flag() {
        let exe = std::path::Path::new(r"C:\Program Files\HyperIO\HyperIO.exe");
        let settings =
            StartupSettings { run_as_admin: false, launch_on_boot: false, silent_start: true };

        let command = startup_command_line_for_path(exe, &settings);

        assert_eq!(command, r#""C:\Program Files\HyperIO\HyperIO.exe" --silent"#);
    }

    #[test]
    fn startup_command_line_leaves_other_settings_untouched() {
        let exe = std::path::Path::new(r"C:\HyperIO.exe");
        let settings =
            StartupSettings { run_as_admin: true, launch_on_boot: true, silent_start: false };

        let command = startup_command_line_for_path(exe, &settings);

        assert_eq!(command, r#""C:\HyperIO.exe""#);
        assert!(settings.run_as_admin);
        assert!(settings.launch_on_boot);
        assert!(!settings.silent_start);
    }

    #[test]
    fn trim_console_logs_keeps_latest_lines_and_caps_limit() {
        let content = (1..=5).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");

        assert_eq!(trim_console_logs(&content, Some(2)), "line 4\nline 5");
        assert_eq!(trim_console_logs(&content, Some(999)), content);
        assert_eq!(trim_console_logs(&content, Some(0)), "line 5");
    }

    #[test]
    fn trim_console_logs_handles_empty_and_trailing_newlines() {
        assert_eq!(trim_console_logs("", Some(10)), "");
        assert_eq!(trim_console_logs("\n", Some(10)), "");
        assert_eq!(trim_console_logs("line 1\nline 2\n", Some(10)), "line 1\nline 2");
    }

    #[test]
    fn trim_console_logs_caps_to_latest_three_hundred_lines() {
        let content = (1..=350).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
        let trimmed = trim_console_logs(&content, Some(350));
        let lines = trimmed.lines().collect::<Vec<_>>();

        assert_eq!(lines.len(), 300);
        assert_eq!(lines.first().copied(), Some("line 51"));
        assert_eq!(lines.last().copied(), Some("line 350"));
    }

    #[test]
    fn read_console_logs_from_path_returns_trimmed_content() {
        let path = temp_path("logs").join("console.log");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "line 1\nline 2\nline 3\n").unwrap();

        let content = read_console_logs_from_path(&path, Some(2));

        assert_eq!(content, "line 2\nline 3");
    }

    #[test]
    fn clear_console_logs_at_path_creates_file_and_empties_it() {
        let path = temp_path("clear").join("nested").join("console.log");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "line 1\nline 2").unwrap();

        clear_console_logs_at_path(&path).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    }

    #[test]
    fn log_open_target_prefers_log_file_when_it_exists() {
        let data_dir = temp_path("open_target_dir");
        let log_path = data_dir.join("console.log");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(&log_path, "line 1").unwrap();

        let target = log_open_target(&log_path, &data_dir);

        assert_eq!(target, log_path);
    }

    #[test]
    fn log_open_target_falls_back_to_data_dir_when_log_missing() {
        let data_dir = temp_path("open_target_missing");
        let log_path = data_dir.join("console.log");

        let target = log_open_target(&log_path, &data_dir);

        assert_eq!(target, data_dir);
    }
}
