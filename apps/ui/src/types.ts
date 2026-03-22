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

export type LocalDisplayInfo = {
  name: string;
  screen_w?: number | null;
  screen_h?: number | null;
};

export type StartupSettings = {
  run_as_admin: boolean;
  launch_on_boot: boolean;
  silent_start: boolean;
};

export type AppRole = "controller" | "controlled";
export type AppMode = "controlled" | "controller" | "settings";
export type InputMode = "remote_control" | "window_streaming";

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
