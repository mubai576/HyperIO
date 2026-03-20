use crate::net::session::TrustRecord;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Storage {
    base_dir: PathBuf,
}

impl Storage {
    pub fn new(base_dir: PathBuf) -> Self {
        Self { base_dir }
    }

    pub fn trust_path(&self) -> PathBuf {
        self.base_dir.join("trust.json")
    }

    pub fn device_id_path(&self) -> PathBuf {
        self.base_dir.join("device_id")
    }

    pub fn config_path(&self) -> PathBuf {
        self.base_dir.join("config.json")
    }

    pub fn load_trust(&self) -> Vec<TrustRecord> {
        let path = self.trust_path();
        let data = fs::read_to_string(&path).unwrap_or_default();
        if data.trim().is_empty() {
            return Vec::new();
        }
        serde_json::from_str(&data).unwrap_or_default()
    }

    pub fn save_trust(&self, list: &[TrustRecord]) {
        let path = self.trust_path();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(data) = serde_json::to_string_pretty(list) {
            let _ = fs::write(path, data);
        }
    }

    pub fn load_or_create_device_id(&self) -> String {
        let config_path = self.config_path();
        let mut config = self.load_config_map();
        if let Some(id) = config.get("device_id").and_then(Value::as_str).map(str::trim)
            && !id.is_empty()
        {
            return id.to_string();
        }

        let legacy_path = self.device_id_path();
        let id = read_trimmed_file(&legacy_path).unwrap_or_else(crate::core::ids::new_device_id);
        config.insert("device_id".to_string(), Value::String(id.clone()));
        let _ = self.save_config_map(&config_path, &config);
        id
    }

    pub fn load_or_create_device_name(&self) -> String {
        let config_path = self.config_path();
        let mut config = self.load_config_map();
        if let Some(name) = config.get("device_name").and_then(Value::as_str).map(str::trim)
            && !name.is_empty()
        {
            return name.to_string();
        }

        let name = crate::core::ids::device_name();
        config.insert("device_name".to_string(), Value::String(name.clone()));
        let _ = self.save_config_map(&config_path, &config);
        name
    }

    fn load_config_map(&self) -> Map<String, Value> {
        let path = self.config_path();
        let data = fs::read_to_string(path).unwrap_or_default();
        if data.trim().is_empty() {
            return Map::new();
        }

        match serde_json::from_str::<Value>(&data) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        }
    }

    fn save_config_map(&self, path: &Path, config: &Map<String, Value>) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("create config dir failed: {e}"))?;
        }
        let data = serde_json::to_string_pretty(config)
            .map_err(|e| format!("serialize config failed: {e}"))?;
        fs::write(path, data).map_err(|e| format!("write config failed: {e}"))
    }
}

fn read_trimmed_file(path: &Path) -> Option<String> {
    let value = fs::read_to_string(path).ok()?;
    let value = value.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}
