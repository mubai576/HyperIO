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
}
