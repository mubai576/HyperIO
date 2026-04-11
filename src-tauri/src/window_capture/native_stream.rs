use std::sync::{Arc, Condvar, Mutex};

use HyperIO as hyperio;
use windows::core::GUID;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFMediaType, IMFTransform, MF_VERSION, MF_MT_ALL_SAMPLES_INDEPENDENT,
    MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
    MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MFMediaType_Video, MFShutdown,
    MFSTARTUP_LITE, MFStartup, MFT_ENUM_FLAG, MFT_ENUM_FLAG_HARDWARE,
    MFT_ENUM_FLAG_SYNCMFT, MFT_MESSAGE_COMMAND_FLUSH, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_END_STREAMING, MFT_MESSAGE_NOTIFY_START_OF_STREAM,
    MFT_REGISTER_TYPE_INFO, MFT_CATEGORY_VIDEO_ENCODER, MFVideoFormat_ARGB32,
    MFVideoFormat_HEVC, MFVideoFormat_NV12, MFVideoInterlace_Progressive, MFTEnum2,
    MFCreateMediaType,
};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED};

#[derive(Clone, Debug)]
pub(crate) struct NativeStreamWorkerConfig {
    pub session_id: String,
    pub preferred_codec: hyperio::stream::StreamCodec,
    pub preferred_target_fps: u32,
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

struct NativeEncoderStatus {
    state: String,
    reason: Option<String>,
}

struct EncoderStreamIds {
    input: u32,
    output: u32,
}

struct ImfPlatformGuard {
    should_uninitialize: bool,
    mf_started: bool,
}

struct ImfHevcEncoderSession {
    transform: IMFTransform,
    width: u32,
    height: u32,
    target_fps: u32,
    bitrate: u32,
    input_subtype: GUID,
    _platform: ImfPlatformGuard,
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

impl ImfPlatformGuard {
    fn initialize() -> Result<Self, String> {
        let mut should_uninitialize = false;
        if let Err(error) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
            let code = format!("{:?}", error.code());
            if !code.contains("RPC_E_CHANGED_MODE") {
                return Err(format!("co_initialize_failed:{error}"));
            }
        } else {
            should_uninitialize = true;
        }

        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }
            .map_err(|error| format!("mf_startup_failed:{error}"))?;

        Ok(Self {
            should_uninitialize,
            mf_started: true,
        })
    }
}

impl Drop for ImfPlatformGuard {
    fn drop(&mut self) {
        if self.mf_started {
            let _ = unsafe { MFShutdown() };
        }
        if self.should_uninitialize {
            unsafe { CoUninitialize() };
        }
    }
}

impl ImfHevcEncoderSession {
    fn initialize(width: u32, height: u32, target_fps: u32) -> Result<Self, String> {
        let platform = ImfPlatformGuard::initialize()?;
        let transform = activate_hevc_encoder_transform()?;
        let stream_ids = resolve_transform_stream_ids(&transform)?;
        let bitrate = estimate_hevc_bitrate(width, height, target_fps);

        let output_type = choose_output_type(&transform, stream_ids.output, width, height, target_fps, bitrate)?;
        unsafe { transform.SetOutputType(stream_ids.output, &output_type, 0) }
            .map_err(|error| format!("set_output_type_failed:{error}"))?;

        let (input_type, input_subtype) =
            choose_input_type(&transform, stream_ids.input, width, height, target_fps)?;
        unsafe { transform.SetInputType(stream_ids.input, &input_type, 0) }
            .map_err(|error| format!("set_input_type_failed:{error}"))?;

        unsafe { transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0) }
            .map_err(|error| format!("process_flush_failed:{error}"))?;
        unsafe { transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0) }
            .map_err(|error| format!("process_begin_streaming_failed:{error}"))?;
        unsafe { transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0) }
            .map_err(|error| format!("process_start_stream_failed:{error}"))?;

        Ok(Self {
            transform,
            width,
            height,
            target_fps,
            bitrate,
            input_subtype,
            _platform: platform,
        })
    }

    fn matches(&self, width: u32, height: u32, target_fps: u32) -> bool {
        self.width == width && self.height == height && self.target_fps == target_fps
    }

    fn status_reason(&self) -> String {
        format!(
            "native_encoder_initialized:{}:{}x{}@{}fps:{}bps; frame_submission_not_implemented",
            guid_label(&self.input_subtype),
            self.width,
            self.height,
            self.target_fps,
            self.bitrate
        )
    }
}

impl Drop for ImfHevcEncoderSession {
    fn drop(&mut self) {
        let _ = unsafe { self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0) };
        let _ = unsafe { self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0) };
    }
}

fn worker_loop(shared: Arc<SharedState>, config: NativeStreamWorkerConfig) {
    let mut encoder_session: Option<ImfHevcEncoderSession> = None;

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

        let encoder_status =
            ensure_native_encoder_session(&config, &frame, &mut encoder_session);
        let codec = hyperio::stream::StreamCodec::PngPreview;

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
        state.snapshot.encoder_state = encoder_status.state;
        state.snapshot.encoder_reason = encoder_status.reason;
        state.snapshot.encoded_frames = state.snapshot.encoded_frames.saturating_add(1);
        state.snapshot.last_frame_ts_ms = Some(packet.meta.source_ts_ms);
        state.snapshot.latest_codec = packet.meta.codec;
        state.latest_packet = Some(packet);
    }
}

fn ensure_native_encoder_session(
    config: &NativeStreamWorkerConfig,
    frame: &PendingFrame,
    encoder_session: &mut Option<ImfHevcEncoderSession>,
) -> NativeEncoderStatus {
    if !config.native_streaming_ready {
        *encoder_session = None;
        return NativeEncoderStatus {
            state: "fallback_preview".to_string(),
            reason: config.native_streaming_reason.clone(),
        };
    }

    if config.preferred_codec != hyperio::stream::StreamCodec::H265 {
        *encoder_session = None;
        return NativeEncoderStatus {
            state: "fallback_preview".to_string(),
            reason: Some("preferred_codec_not_h265".to_string()),
        };
    }

    if frame.width == 0 || frame.height == 0 {
        *encoder_session = None;
        return NativeEncoderStatus {
            state: "native_encoder_init_failed".to_string(),
            reason: Some("empty_frame_dimensions".to_string()),
        };
    }

    if let Some(session) = encoder_session.as_ref()
        && session.matches(frame.width, frame.height, config.preferred_target_fps)
    {
        return NativeEncoderStatus {
            state: "native_encoder_initialized".to_string(),
            reason: Some(session.status_reason()),
        };
    }

    *encoder_session = None;
    match ImfHevcEncoderSession::initialize(frame.width, frame.height, config.preferred_target_fps) {
        Ok(session) => {
            let reason = session.status_reason();
            log_native_event(&format!(
                "[stream-native] event=encoder_init session={} state=ready size={}x{} fps={} reason={}",
                config.session_id, frame.width, frame.height, config.preferred_target_fps, reason
            ));
            *encoder_session = Some(session);
            NativeEncoderStatus {
                state: "native_encoder_initialized".to_string(),
                reason: Some(reason),
            }
        }
        Err(error) => {
            log_native_event(&format!(
                "[stream-native] event=encoder_init session={} state=failed size={}x{} fps={} reason={}",
                config.session_id, frame.width, frame.height, config.preferred_target_fps, error
            ));
            NativeEncoderStatus {
                state: "native_encoder_init_failed".to_string(),
                reason: Some(error),
            }
        }
    }
}

fn activate_hevc_encoder_transform() -> Result<IMFTransform, String> {
    let output_type = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: MFVideoFormat_HEVC,
    };

    for flags in [MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SYNCMFT] {
        let activations = enum_encoder_activations(flags, &output_type)?;
        if let Some(transform) = try_activate_first_transform(&activations)? {
            return Ok(transform);
        }
    }

    Err("hevc_encoder_not_available".to_string())
}

fn enum_encoder_activations(
    flags: MFT_ENUM_FLAG,
    output_type: &MFT_REGISTER_TYPE_INFO,
) -> Result<Vec<IMFActivate>, String> {
    let mut activates_ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut activate_count = 0u32;
    unsafe {
        MFTEnum2(
            MFT_CATEGORY_VIDEO_ENCODER,
            flags,
            None,
            Some(output_type as *const _),
            None::<&windows::Win32::Media::MediaFoundation::IMFAttributes>,
            &mut activates_ptr,
            &mut activate_count,
        )
    }
    .map_err(|error| format!("mft_enum2_failed:{error}"))?;

    if activates_ptr.is_null() || activate_count == 0 {
        return Ok(Vec::new());
    }

    let activations = unsafe {
        std::slice::from_raw_parts(activates_ptr, activate_count as usize)
            .iter()
            .filter_map(|activate| activate.clone())
            .collect::<Vec<_>>()
    };
    unsafe { CoTaskMemFree(Some(activates_ptr.cast())) };
    Ok(activations)
}

fn try_activate_first_transform(activations: &[IMFActivate]) -> Result<Option<IMFTransform>, String> {
    let mut last_error = None;
    for activate in activations {
        match unsafe { activate.ActivateObject::<IMFTransform>() } {
            Ok(transform) => return Ok(Some(transform)),
            Err(error) => last_error = Some(format!("activate_encoder_failed:{error}")),
        }
    }

    if let Some(error) = last_error {
        Err(error)
    } else {
        Ok(None)
    }
}

fn resolve_transform_stream_ids(transform: &IMFTransform) -> Result<EncoderStreamIds, String> {
    let mut input_count = 0u32;
    let mut output_count = 0u32;
    unsafe { transform.GetStreamCount(&mut input_count, &mut output_count) }
        .map_err(|error| format!("get_stream_count_failed:{error}"))?;

    if input_count == 0 || output_count == 0 {
        return Err(format!("invalid_stream_counts:{input_count}:{output_count}"));
    }

    let mut input_ids = vec![0u32; input_count as usize];
    let mut output_ids = vec![0u32; output_count as usize];
    match unsafe { transform.GetStreamIDs(&mut input_ids, &mut output_ids) } {
        Ok(()) => Ok(EncoderStreamIds {
            input: input_ids[0],
            output: output_ids[0],
        }),
        Err(_) => Ok(EncoderStreamIds { input: 0, output: 0 }),
    }
}

fn choose_output_type(
    transform: &IMFTransform,
    output_stream_id: u32,
    width: u32,
    height: u32,
    target_fps: u32,
    bitrate: u32,
) -> Result<IMFMediaType, String> {
    let base = find_available_media_type(transform, output_stream_id, true, &[MFVideoFormat_HEVC])?;
    let output_type = clone_media_type(&base)?;
    configure_common_video_type(&output_type, MFVideoFormat_HEVC, width, height, target_fps)?;
    unsafe { output_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate) }
        .map_err(|error| format!("set_avg_bitrate_failed:{error}"))?;
    unsafe { output_type.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1) }
        .map_err(|error| format!("set_all_samples_independent_failed:{error}"))?;
    Ok(output_type)
}

fn choose_input_type(
    transform: &IMFTransform,
    input_stream_id: u32,
    width: u32,
    height: u32,
    target_fps: u32,
) -> Result<(IMFMediaType, GUID), String> {
    let preferred_subtypes = [MFVideoFormat_ARGB32, MFVideoFormat_NV12];
    let (base, subtype) =
        find_available_media_type_with_fallback(transform, input_stream_id, false, &preferred_subtypes)?;
    let input_type = clone_media_type(&base)?;
    configure_common_video_type(&input_type, subtype, width, height, target_fps)?;
    Ok((input_type, subtype))
}

fn find_available_media_type(
    transform: &IMFTransform,
    stream_id: u32,
    is_output: bool,
    preferred_subtypes: &[GUID],
) -> Result<IMFMediaType, String> {
    find_available_media_type_with_fallback(transform, stream_id, is_output, preferred_subtypes)
        .map(|(media_type, _)| media_type)
}

fn find_available_media_type_with_fallback(
    transform: &IMFTransform,
    stream_id: u32,
    is_output: bool,
    preferred_subtypes: &[GUID],
) -> Result<(IMFMediaType, GUID), String> {
    let mut index = 0u32;
    let mut first_available = None;

    loop {
        let media_type = if is_output {
            unsafe { transform.GetOutputAvailableType(stream_id, index) }
        } else {
            unsafe { transform.GetInputAvailableType(stream_id, index) }
        };

        let media_type = match media_type {
            Ok(media_type) => media_type,
            Err(error) => {
                if let Some((media_type, subtype)) = first_available {
                    return Ok((media_type, subtype));
                }
                return Err(format!(
                    "{}_available_type_enumeration_failed:{}",
                    if is_output { "output" } else { "input" },
                    error
                ));
            }
        };

        let subtype =
            unsafe { media_type.GetGUID(&MF_MT_SUBTYPE) }.unwrap_or_default();
        let cloned = clone_media_type(&media_type)?;
        if first_available.is_none() {
            first_available = Some((cloned.clone(), subtype));
        }
        if preferred_subtypes.iter().any(|preferred| *preferred == subtype) {
            return Ok((cloned, subtype));
        }

        index = index.saturating_add(1);
    }
}

fn clone_media_type(source: &IMFMediaType) -> Result<IMFMediaType, String> {
    let cloned = unsafe { MFCreateMediaType() }
        .map_err(|error| format!("create_media_type_failed:{error}"))?;
    unsafe { source.CopyAllItems(&cloned) }
        .map_err(|error| format!("copy_media_type_failed:{error}"))?;
    Ok(cloned)
}

fn configure_common_video_type(
    media_type: &IMFMediaType,
    subtype: GUID,
    width: u32,
    height: u32,
    target_fps: u32,
) -> Result<(), String> {
    unsafe { media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video) }
        .map_err(|error| format!("set_major_type_failed:{error}"))?;
    unsafe { media_type.SetGUID(&MF_MT_SUBTYPE, &subtype) }
        .map_err(|error| format!("set_subtype_failed:{error}"))?;
    unsafe { media_type.SetUINT64(&MF_MT_FRAME_SIZE, pack_ratio(width, height)) }
        .map_err(|error| format!("set_frame_size_failed:{error}"))?;
    unsafe { media_type.SetUINT64(&MF_MT_FRAME_RATE, pack_ratio(target_fps.max(1), 1)) }
        .map_err(|error| format!("set_frame_rate_failed:{error}"))?;
    unsafe {
        media_type.SetUINT32(
            &MF_MT_INTERLACE_MODE,
            MFVideoInterlace_Progressive.0 as u32,
        )
    }
    .map_err(|error| format!("set_interlace_mode_failed:{error}"))?;
    unsafe { media_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_ratio(1, 1)) }
        .map_err(|error| format!("set_pixel_aspect_ratio_failed:{error}"))?;
    Ok(())
}

fn estimate_hevc_bitrate(width: u32, height: u32, target_fps: u32) -> u32 {
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    let fps = u64::from(target_fps.max(1));
    let estimated = pixels.saturating_mul(fps).saturating_mul(12) / 100;
    estimated.clamp(4_000_000, 80_000_000) as u32
}

fn pack_ratio(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low.max(1))
}

fn guid_label(guid: &GUID) -> &'static str {
    if *guid == MFVideoFormat_ARGB32 {
        "argb32"
    } else if *guid == MFVideoFormat_NV12 {
        "nv12"
    } else if *guid == MFVideoFormat_HEVC {
        "hevc"
    } else {
        "unknown"
    }
}

fn log_native_event(message: &str) {
    let line = format!("{} {}", now_ms(), message);
    if hyperio::core::log::should_echo_stderr() {
        eprintln!("{line}");
    }
    hyperio::core::log::append_console_log_line(&line);
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::{estimate_hevc_bitrate, pack_ratio};

    #[test]
    fn bitrate_heuristic_prefers_reasonable_hd_defaults() {
        assert_eq!(estimate_hevc_bitrate(1920, 1080, 60), 14_929_920);
    }

    #[test]
    fn bitrate_heuristic_clamps_small_and_large_streams() {
        assert_eq!(estimate_hevc_bitrate(320, 240, 15), 4_000_000);
        assert_eq!(estimate_hevc_bitrate(7680, 4320, 120), 80_000_000);
    }

    #[test]
    fn pack_ratio_uses_mf_high_low_layout() {
        assert_eq!(pack_ratio(1920, 1080), 8_246_337_209_400);
    }
}
