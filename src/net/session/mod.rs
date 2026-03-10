#[derive(Clone, Debug)]
pub struct TrustRecord {
    pub peer_id: String,
    pub peer_name: String,
    pub allowed_caps: u32,
    pub trust_level: u8,
}
