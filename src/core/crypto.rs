use sha2::{Digest, Sha256};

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
