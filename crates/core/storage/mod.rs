use crate::net::session::TrustRecord;
use std::fs;
use std::path::PathBuf;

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

    pub fn device_name_path(&self) -> PathBuf {
        self.base_dir.join("device_name")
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
        let path = self.device_id_path();
        if let Ok(id) = fs::read_to_string(&path) {
            let id = id.trim().to_string();
            if !id.is_empty() {
                return id;
            }
        }
        let id = crate::core::ids::new_device_id();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(path, &id);
        id
    }

    pub fn load_or_create_device_name(&self) -> String {
        let path = self.device_name_path();
        if let Ok(name) = fs::read_to_string(&path) {
            let name = name.trim().to_string();
            if !name.is_empty() {
                return name;
            }
        }
        let name = crate::core::ids::device_name();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(path, &name);
        name
    }
}
