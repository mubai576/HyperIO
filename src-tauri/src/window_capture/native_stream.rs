use std::sync::{Arc, Condvar, Mutex};

use HyperIO as hyperio;

#[derive(Clone, Debug)]
pub(crate) struct NativeStreamWorkerConfig {
    pub session_id: String,
    pub preferred_codec: hyperio::stream::StreamCodec,
    pub native_streaming_ready: bool,
    pub native_streaming_reason: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingFrame {
    pub source_ts_ms: u64,
    pub width: u32,
    pub height: u32,
    pub pixel_format: String,
    pub png_bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) struct NativeEncodedPacket {
    pub meta: hyperio::stream::EncodedFrameMeta,
    pub pixel_format: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) struct NativeStreamWorkerSnapshot {
    pub encoder_state: String,
    pub encoder_reason: Option<String>,
    pub submitted_frames: u64,
    pub encoded_frames: u64,
    pub dropped_old_frames: u64,
    pub last_frame_ts_ms: Option<u64>,
    pub latest_codec: hyperio::stream::StreamCodec,
}

impl NativeStreamWorkerSnapshot {
    fn new(config: &NativeStreamWorkerConfig) -> Self {
        Self {
            encoder_state: if config.native_streaming_ready {
                "native_requested".to_string()
            } else {
                "fallback_preview".to_string()
            },
            encoder_reason: config.native_streaming_reason.clone(),
            submitted_frames: 0,
            encoded_frames: 0,
            dropped_old_frames: 0,
            last_frame_ts_ms: None,
            latest_codec: hyperio::stream::StreamCodec::Unknown,
        }
    }
}

#[derive(Clone)]
pub(crate) struct NativeStreamWorkerHandle {
    shared: Arc<SharedState>,
}

struct SharedState {
    mutex: Mutex<WorkerState>,
    cv: Condvar,
}

struct WorkerState {
    closed: bool,
    pending: Option<PendingFrame>,
    latest_packet: Option<NativeEncodedPacket>,
    snapshot: NativeStreamWorkerSnapshot,
}

pub(crate) fn spawn_native_stream_worker(
    config: NativeStreamWorkerConfig,
) -> NativeStreamWorkerHandle {
    let shared = Arc::new(SharedState {
        mutex: Mutex::new(WorkerState {
            closed: false,
            pending: None,
            latest_packet: None,
            snapshot: NativeStreamWorkerSnapshot::new(&config),
        }),
        cv: Condvar::new(),
    });

    let worker_shared = shared.clone();
    std::thread::spawn(move || worker_loop(worker_shared, config));

    NativeStreamWorkerHandle { shared }
}

impl NativeStreamWorkerHandle {
    pub(crate) fn submit_png_frame(&self, frame: PendingFrame) {
        let Ok(mut state) = self.shared.mutex.lock() else {
            return;
        };
        state.snapshot.submitted_frames = state.snapshot.submitted_frames.saturating_add(1);
        if state.pending.is_some() {
            state.snapshot.dropped_old_frames =
                state.snapshot.dropped_old_frames.saturating_add(1);
        }
        state.pending = Some(frame);
        self.shared.cv.notify_one();
    }

    pub(crate) fn take_latest_packet(&self) -> Option<NativeEncodedPacket> {
        self.shared.mutex.lock().ok()?.latest_packet.take()
    }

    pub(crate) fn snapshot(&self) -> NativeStreamWorkerSnapshot {
        self.shared
            .mutex
            .lock()
            .map(|state| state.snapshot.clone())
            .unwrap_or_else(|_| NativeStreamWorkerSnapshot {
                encoder_state: "worker_lock_failed".to_string(),
                encoder_reason: Some("worker_lock_failed".to_string()),
                submitted_frames: 0,
                encoded_frames: 0,
                dropped_old_frames: 0,
                last_frame_ts_ms: None,
                latest_codec: hyperio::stream::StreamCodec::Unknown,
            })
    }

    pub(crate) fn close(&self) {
        if let Ok(mut state) = self.shared.mutex.lock() {
            state.closed = true;
            self.shared.cv.notify_all();
        }
    }
}

fn worker_loop(shared: Arc<SharedState>, config: NativeStreamWorkerConfig) {
    loop {
        let frame = {
            let Ok(state) = shared.mutex.lock() else {
                return;
            };
            let mut state = match shared
                .cv
                .wait_while(state, |state| !state.closed && state.pending.is_none())
            {
                Ok(state) => state,
                Err(_) => return,
            };
            if state.closed {
                return;
            }
            state.pending.take()
        };

        let Some(frame) = frame else {
            continue;
        };

        let codec = hyperio::stream::StreamCodec::PngPreview;
        let encoder_reason = if config.native_streaming_ready
            && config.preferred_codec == hyperio::stream::StreamCodec::H265
        {
            Some("h265_encoder_session_not_implemented".to_string())
        } else {
            config.native_streaming_reason.clone()
        };
        let encoder_state = if config.native_streaming_ready
            && config.preferred_codec == hyperio::stream::StreamCodec::H265
        {
            "fallback_preview_active".to_string()
        } else {
            "fallback_preview".to_string()
        };

        let packet = NativeEncodedPacket {
            meta: hyperio::stream::EncodedFrameMeta {
                session_id: config.session_id.clone(),
                frame_id: format!("{}:{}", config.session_id, frame.source_ts_ms),
                codec,
                ts_ms: now_ms(),
                source_ts_ms: frame.source_ts_ms,
                width: frame.width,
                height: frame.height,
                bytes_len: frame.png_bytes.len(),
                key_frame: true,
                dropped_old_frames: 0,
            },
            pixel_format: frame.pixel_format.clone(),
            bytes: frame.png_bytes,
        };

        let Ok(mut state) = shared.mutex.lock() else {
            return;
        };
        state.snapshot.encoder_state = encoder_state;
        state.snapshot.encoder_reason = encoder_reason;
        state.snapshot.encoded_frames = state.snapshot.encoded_frames.saturating_add(1);
        state.snapshot.last_frame_ts_ms = Some(packet.meta.source_ts_ms);
        state.snapshot.latest_codec = packet.meta.codec;
        state.latest_packet = Some(packet);
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
