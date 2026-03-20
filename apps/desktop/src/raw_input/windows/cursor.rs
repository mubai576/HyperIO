use HyperIO as hyperio;
use std::sync::Arc;

pub(super) struct RawState {
    pub(super) last_move: std::time::Instant,
    pub(super) local_w: i32,
    pub(super) local_h: i32,
    pub(super) cursor: VirtualCursor,
    pub(super) remote_active: bool,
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

    pub(super) fn update(&mut self, dx: i32, dy: i32, min_gx: f64, max_gx: f64, max_gy: f64) {
        self.gx = (self.gx + dx as f64).clamp(min_gx, max_gx);
        self.gy = (self.gy + dy as f64).clamp(0.0, max_gy);
    }

    pub(super) fn is_remote(&self) -> bool {
        self.gx < 0.0
    }

    pub(super) fn gx(&self) -> f64 {
        self.gx
    }

    pub(super) fn gy(&self) -> f64 {
        self.gy
    }
}
