use HyperIO as hyperio;
use std::sync::Arc;

pub(super) struct RawState {
    pub(super) last_move: std::time::Instant,
    pub(super) local_w: i32,
    pub(super) local_h: i32,
    pub(super) cursor: VirtualCursor,
    pub(super) arbiter: hyperio::input::InputArbiter,
    pub(super) remote_active: bool,
    pub(super) active_peer_id: Option<String>,
    pub(super) active_peer_origin_x: i32,
    pub(super) active_peer_origin_y: i32,
    pub(super) active_peer_w: u32,
    pub(super) active_peer_h: u32,
    pub(super) remote_entered_at: Option<std::time::Instant>,
    pub(super) app_state: Arc<hyperio::AppState>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct VirtualCursor {
    gx: f64,
    gy: f64,
    initialized: bool,
}

impl VirtualCursor {
    pub(super) fn new() -> Self {
        Self { gx: 0.0, gy: 0.0, initialized: false }
    }

    pub(super) fn init_from_cursor(&mut self, x: i32, y: i32) {
        if !self.initialized {
            self.gx = x as f64;
            self.gy = y as f64;
            self.initialized = true;
        }
    }

    pub(super) fn move_to(&mut self, gx: f64, gy: f64) {
        self.gx = gx;
        self.gy = gy;
    }

    pub(super) fn gx(&self) -> f64 {
        self.gx
    }

    pub(super) fn gy(&self) -> f64 {
        self.gy
    }
}
