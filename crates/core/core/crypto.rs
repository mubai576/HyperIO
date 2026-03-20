use sha2::{Digest, Sha256};
use std::sync::{Arc, RwLock};

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let out = hasher.finalize();
    hex::encode(out)
}

pub fn is_valid_pair_code(code: &str) -> bool {
    if code.len() != 6 {
        return false;
    }
    code.chars().all(|c| c.is_ascii_digit())
}

pub fn pair_code_hash_from_code(code: &str) -> Option<String> {
    if code.is_empty() {
        return Some(String::new());
    }
    if !is_valid_pair_code(code) {
        return None;
    }
    Some(sha256_hex(code))
}

pub type SharedString = Arc<RwLock<String>>;

pub fn shared_string(initial: String) -> SharedString {
    Arc::new(RwLock::new(initial))
}

pub fn update_pair_code_hash(shared: &SharedString, code: &str) -> bool {
    match pair_code_hash_from_code(code) {
        Some(hash) => {
            if let Ok(mut guard) = shared.write() {
                *guard = hash;
            }
            true
        }
        None => false,
    }
}
