use std::time::{SystemTime, UNIX_EPOCH};

pub fn new_device_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("dev-{ts}")
}
