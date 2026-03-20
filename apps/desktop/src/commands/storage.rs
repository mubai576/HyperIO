use crate::storage::UiStorage;
use serde_json::Value;
use std::collections::HashMap;

#[tauri::command]
pub(crate) fn storage_get(
    storage: tauri::State<'_, UiStorage>,
    key: String,
) -> Result<Option<Value>, String> {
    storage.get(&key)
}

#[tauri::command]
pub(crate) fn storage_get_many(
    storage: tauri::State<'_, UiStorage>,
    keys: Vec<String>,
) -> Result<HashMap<String, Value>, String> {
    storage.get_many(&keys)
}

#[tauri::command]
pub(crate) fn storage_set(
    storage: tauri::State<'_, UiStorage>,
    key: String,
    value: Value,
) -> Result<(), String> {
    storage.set(key, value)
}

#[tauri::command]
pub(crate) fn storage_remove(
    storage: tauri::State<'_, UiStorage>,
    key: String,
) -> Result<(), String> {
    storage.remove(&key)
}
