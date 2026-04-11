pub mod discovery;
pub mod protocol;
pub mod quic;
pub mod session;

pub type Capabilities = u32;

pub const CAP_INPUT: Capabilities = 1 << 0;
pub const CAP_CLIPBOARD: Capabilities = 1 << 1;
pub const CAP_FILE: Capabilities = 1 << 2;
pub const CAP_STREAM: Capabilities = 1 << 3;
pub const CAP_NATIVE_PLAYBACK: Capabilities = 1 << 4;

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub version: String,
    pub capabilities: Capabilities,
}
