export type PeerInfo = {
  id: string;
  name: string;
  addr: string;
  state: string;
  caps: number;
  connected_online: boolean;
  discovery_online: boolean;
  last_error?: string | null;
  pending_since_ms?: number | null;
  retry_count?: number | null;
  retry_enabled?: boolean | null;
  user_initiated?: boolean | null;
  screen_w?: number | null;
  screen_h?: number | null;
};

export type PermissionStatus = {
  platform: string;
  is_admin: boolean;
  clipboard_ok: boolean;
  clipboard_error?: string | null;
};

export type CaptureCapabilities = {
  windows_graphics_capture_supported: boolean;
  windows_graphics_capture_ready: boolean;
  windows_graphics_capture_reason?: string | null;
};

export type LocalDisplayInfo = {
  name: string;
  screen_w?: number | null;
  screen_h?: number | null;
  origin_x?: number | null;
  origin_y?: number | null;
  desktop_w?: number | null;
  desktop_h?: number | null;
};

export type StartupSettings = {
  run_as_admin: boolean;
  launch_on_boot: boolean;
  silent_start: boolean;
};

export type AppRole = "controller" | "controlled";
export type AppMode = "controlled" | "controller" | "settings";
export type InputMode = "remote_control" | "window_streaming";
export type CaptureProvider = "metadata_only" | "windows_graphics_capture";
export type CaptureBackend =
  | "metadata_only"
  | "gdi_compat"
  | "windows_graphics_capture";

export type RecentPeer = {
  id: string;
  name: string;
  addr: string;
  lastSeen: number;
};

export type VirtualCursorState = {
  x: number;
  y: number;
  visible: boolean;
  remote_active: boolean;
};

export type StreamableWindowInfo = {
  window_id: string;
  title: string;
  app_name: string;
  process_id: number;
  x: number;
  y: number;
  width: number;
  height: number;
  minimized: boolean;
};

export type WindowStreamSession = {
  session_id: string;
  window_id: string;
  title: string;
  app_name: string;
  host_peer_id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  active: boolean;
  stream_state: "starting" | "streaming" | "stopped" | "failed";
  started_at_ms: number;
  last_frame_ts_ms?: number | null;
  frame_count: number;
  error?: string | null;
  source_x: number;
  source_y: number;
  minimized: boolean;
  capture_provider: CaptureProvider;
  effective_capture_provider: CaptureProvider;
  capture_backend: CaptureBackend;
  pixel_format: string;
  bytes_len: number;
  preview_available: boolean;
  preview_updated_at_ms?: number | null;
  fallback_reason?: string | null;
  first_frame_latency_ms?: number | null;
  last_capture_started_at_ms?: number | null;
  last_capture_duration_ms?: number | null;
  consecutive_fallback_count: number;
  last_capture_error?: string | null;
};

export type WindowStreamPreview = {
  session_id: string;
  data_url: string;
  updated_at_ms: number;
  width: number;
  height: number;
};

export type WindowStreamFrameSnapshot = {
  session_id: string;
  resource_id: string;
  updated_at_ms: number;
  width: number;
  height: number;
  pixel_format: string;
  bytes_len: number;
};

export type WindowFrameResource = {
  resource_id: string;
  data_url: string;
  mime_type: string;
  bytes_len: number;
  updated_at_ms: number;
  width: number;
  height: number;
};

export type WindowStreamEvent = {
  session_id: string;
  ts_ms: number;
  event: string;
  capture_provider: CaptureProvider;
  effective_capture_provider: CaptureProvider;
  capture_backend: CaptureBackend;
  message: string;
};

export type RemoteWindowStreamSurface = {
  session_id: string;
  host_peer_id: string;
  title: string;
  app_name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  frame_width: number;
  frame_height: number;
  crop_x: number;
  crop_y: number;
  crop_width: number;
  crop_height: number;
  stream_state: string;
  preview_data_url?: string | null;
  updated_at_ms: number;
};
