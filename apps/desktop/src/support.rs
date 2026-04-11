use serde_json::{Map, Value};
use tauri::Manager;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct StartupSettings {
    pub(crate) run_as_admin: bool,
    pub(crate) launch_on_boot: bool,
    pub(crate) silent_start: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DesktopBounds {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OverlayDisplayInfo {
    pub(crate) name: String,
    pub(crate) monitor_width: u32,
    pub(crate) monitor_height: u32,
    pub(crate) offset_x: i32,
    pub(crate) offset_y: i32,
    pub(crate) desktop_width: u32,
    pub(crate) desktop_height: u32,
}

impl StartupSettings {
    pub(crate) fn load() -> Self {
        Self::load_from_path(&config_path())
    }

    pub(crate) fn load_from_path(path: &std::path::Path) -> Self {
        let legacy_path = legacy_startup_settings_path(path);
        let mut config = load_config_map_with_legacy(path, Some(&legacy_path));
        let settings = StartupSettings {
            run_as_admin: config
                .remove("run_as_admin")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            launch_on_boot: config
                .remove("launch_on_boot")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            silent_start: config
                .remove("silent_start")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
        };

        let _ = settings.save_to_path(path);
        settings
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        self.save_to_path(&config_path())
    }

    pub(crate) fn save_to_path(&self, path: &std::path::Path) -> Result<(), String> {
        let legacy_path = legacy_startup_settings_path(path);
        let mut config = load_config_map_with_legacy(path, Some(&legacy_path));
        config.insert("run_as_admin".to_string(), Value::Bool(self.run_as_admin));
        config.insert("launch_on_boot".to_string(), Value::Bool(self.launch_on_boot));
        config.insert("silent_start".to_string(), Value::Bool(self.silent_start));
        save_config_map(path, &config).map_err(|e| format!("write settings failed: {e}"))
    }
}

pub(crate) fn config_path() -> std::path::PathBuf {
    std::path::PathBuf::from("data").join("config.json")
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

fn load_config_map_with_legacy(
    path: &std::path::Path,
    legacy_path: Option<&std::path::Path>,
) -> Map<String, Value> {
    load_json_object(path).or_else(|| legacy_path.and_then(load_json_object)).unwrap_or_default()
}

fn load_json_object(path: &std::path::Path) -> Option<Map<String, Value>> {
    let data = std::fs::read_to_string(path).ok()?;
    if data.trim().is_empty() {
        return Some(Map::new());
    }

    match serde_json::from_str::<Value>(&data).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

fn save_config_map(path: &std::path::Path, config: &Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create config dir failed: {e}"))?;
    }
    let data = serde_json::to_string_pretty(config)
        .map_err(|e| format!("serialize config failed: {e}"))?;
    std::fs::write(path, data).map_err(|e| format!("write config failed: {e}"))
}

fn legacy_startup_settings_path(config_path: &std::path::Path) -> std::path::PathBuf {
    config_path.with_file_name("settings.json")
}

pub(crate) fn virtual_desktop_bounds(app: &tauri::AppHandle) -> Option<DesktopBounds> {
    let monitors = app.available_monitors().ok()?;
    let first = monitors.first()?;

    let mut min_x = first.position().x;
    let mut min_y = first.position().y;
    let mut max_x = first
        .position()
        .x
        .saturating_add(i32::try_from(first.size().width).ok()?);
    let mut max_y = first
        .position()
        .y
        .saturating_add(i32::try_from(first.size().height).ok()?);

    for monitor in monitors.iter().skip(1) {
        let width = i32::try_from(monitor.size().width).ok()?;
        let height = i32::try_from(monitor.size().height).ok()?;
        min_x = min_x.min(monitor.position().x);
        min_y = min_y.min(monitor.position().y);
        max_x = max_x.max(monitor.position().x.saturating_add(width));
        max_y = max_y.max(monitor.position().y.saturating_add(height));
    }

    let width = u32::try_from(max_x.saturating_sub(min_x)).ok()?;
    let height = u32::try_from(max_y.saturating_sub(min_y)).ok()?;
    if width == 0 || height == 0 {
        return None;
    }

    Some(DesktopBounds { x: min_x, y: min_y, width, height })
}

pub(crate) fn overlay_display_info(app: &tauri::AppHandle) -> Option<OverlayDisplayInfo> {
    let desktop = virtual_desktop_bounds(app)?;
    let main = app.get_webview_window("main")?;
    let monitor = main.current_monitor().ok().flatten()?;
    let offset_x = monitor.position().x.saturating_sub(desktop.x);
    let offset_y = monitor.position().y.saturating_sub(desktop.y);

    Some(OverlayDisplayInfo {
        name: monitor
            .name()
            .cloned()
            .unwrap_or_else(|| "Current Display".to_string()),
        monitor_width: monitor.size().width,
        monitor_height: monitor.size().height,
        offset_x,
        offset_y,
        desktop_width: desktop.width,
        desktop_height: desktop.height,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        StartupSettings, clear_console_logs_at_path, config_path, log_open_target,
        read_console_logs_from_path, startup_command_line_for_path, trim_console_logs,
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
        let path = temp_path("settings").join("config.json");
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
        let path = temp_path("mkdir").join("nested").join("config.json");
        let settings =
            StartupSettings { run_as_admin: false, launch_on_boot: true, silent_start: true };

        settings.save_to_path(&path).unwrap();

        assert!(path.exists());
    }

    #[test]
    fn startup_settings_load_defaults_on_invalid_json() {
        let path = temp_path("invalid").join("config.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not-json").unwrap();

        let loaded = StartupSettings::load_from_path(&path);

        assert!(!loaded.run_as_admin);
        assert!(!loaded.launch_on_boot);
        assert!(!loaded.silent_start);
    }

    #[test]
    fn startup_settings_can_migrate_legacy_settings_file() {
        let path = temp_path("legacy").join("config.json");
        let legacy = path.with_file_name("settings.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &legacy,
            r#"{"run_as_admin":true,"launch_on_boot":false,"silent_start":true}"#,
        )
        .unwrap();

        let loaded = StartupSettings::load_from_path(&path);

        assert!(loaded.run_as_admin);
        assert!(!loaded.launch_on_boot);
        assert!(loaded.silent_start);
        assert!(path.exists());
    }

    #[test]
    fn config_path_uses_config_json_name() {
        assert_eq!(config_path(), std::path::PathBuf::from("data").join("config.json"));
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
