use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) struct UiStorage {
    path: PathBuf,
    lock: Mutex<()>,
}

impl UiStorage {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path, lock: Mutex::new(()) }
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<Value>, String> {
        let _guard = self.lock.lock().map_err(|_| "storage lock poisoned".to_string())?;
        let store = load_store(&self.path)?;
        Ok(store.get(key).cloned())
    }

    pub(crate) fn get_many(&self, keys: &[String]) -> Result<HashMap<String, Value>, String> {
        let _guard = self.lock.lock().map_err(|_| "storage lock poisoned".to_string())?;
        let store = load_store(&self.path)?;
        Ok(keys
            .iter()
            .filter_map(|key| store.get(key).cloned().map(|value| (key.clone(), value)))
            .collect())
    }

    pub(crate) fn set(&self, key: String, value: Value) -> Result<(), String> {
        let _guard = self.lock.lock().map_err(|_| "storage lock poisoned".to_string())?;
        let mut store = load_store(&self.path)?;
        store.insert(key, value);
        save_store(&self.path, &store)
    }

    pub(crate) fn remove(&self, key: &str) -> Result<(), String> {
        let _guard = self.lock.lock().map_err(|_| "storage lock poisoned".to_string())?;
        let mut store = load_store(&self.path)?;
        store.remove(key);
        save_store(&self.path, &store)
    }
}

fn load_store(path: &Path) -> Result<Map<String, Value>, String> {
    let data = std::fs::read_to_string(path).unwrap_or_default();
    if data.trim().is_empty() {
        return Ok(Map::new());
    }

    let value: Value =
        serde_json::from_str(&data).map_err(|e| format!("parse ui store failed: {e}"))?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err("ui store root must be a JSON object".to_string()),
    }
}

fn save_store(path: &Path, store: &Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create ui store dir failed: {e}"))?;
    }
    let data = serde_json::to_string_pretty(store)
        .map_err(|e| format!("serialize ui store failed: {e}"))?;
    std::fs::write(path, data).map_err(|e| format!("write ui store failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::UiStorage;
    use serde_json::json;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        path.push(format!("hyperio_ui_store_{name}_{stamp}.json"));
        path
    }

    #[test]
    fn storage_roundtrip_and_remove_work() {
        let store = UiStorage::new(temp_path("roundtrip"));

        store.set("alpha".to_string(), json!({ "ok": true })).unwrap();
        store.set("beta".to_string(), json!(123)).unwrap();

        assert_eq!(store.get("alpha").unwrap(), Some(json!({ "ok": true })));
        assert_eq!(store.get("beta").unwrap(), Some(json!(123)));

        store.remove("alpha").unwrap();

        assert_eq!(store.get("alpha").unwrap(), None);
        assert_eq!(store.get("beta").unwrap(), Some(json!(123)));
    }
}
