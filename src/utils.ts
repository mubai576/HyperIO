import type { AppMode, PeerInfo } from "./types";

export const STORAGE = {
  role: "hyperio.role",
  mode: "hyperio.mode",
  inputMode: "hyperio.input_mode",
  captureProvider: "hyperio.capture_provider",
  captureProviderUserSet: "hyperio.capture_provider_user_set",
  pairCode: "hyperio.pair_code",
  peersCache: "hyperio.peers_cache",
  recents: "hyperio.recents",
  collapsed: "hyperio.peer_collapsed",
  permissionAck: "hyperio.permission_ack",
  permissionSuppress: "hyperio.permission_suppress",
  mouseRateHz: "hyperio.mouse_rate_hz",
  runAsAdmin: "hyperio.run_as_admin",
  launchOnBoot: "hyperio.launch_on_boot",
  silentStart: "hyperio.silent_start",
  controllerPositions: "hyperio.controller.positions.v1",
  controllerLayout: "hyperio.controller.layout.v2",
} as const;

export const formatTimestamp = (ts: number) =>
  new Date(ts).toLocaleString([], {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });

export const statusLabel = (
  mode: AppMode,
  totalOnline: number,
  pendingCount: number
) => {
  if (mode === "controlled") {
    return pendingCount > 0 ? `等待接入请求 ${pendingCount}` : "等待接入请求";
  }
  if (mode === "settings") return "启动与输入设置";
  return `在线 ${totalOnline}`;
};

export const isPendingPeer = (peer: PeerInfo) =>
  peer.state === "pending" || peer.pending_since_ms != null;

export const screenLabel = (peer: PeerInfo) => {
  if (!peer.screen_w || !peer.screen_h) return "未知分辨率";
  return `${peer.screen_w}x${peer.screen_h}`;
};

export const pendingLabel = (peer: PeerInfo) => {
  if (!peer.retry_enabled) return "等待授权";
  return `等待授权 ${Math.min((peer.retry_count ?? 0) + 1, 5)}/5`;
};

export const peerErrorLabel = (error: string) => {
  if (error === "fingerprint mismatch") return "设备身份已变化，需要重新授权";
  if (error === "waiting_reconnect") return "等待对端重新连接";
  if (error === "no_common_caps") return "能力不匹配，无法建立连接";
  if (error === "timeout") return "等待超时，请重试";
  return error;
};

export const peerConnectionState = (peer: PeerInfo) => {
  if (peer.last_error === "fingerprint mismatch") {
    return {
      tone: "error",
      label: "身份变化",
      detail: "证书指纹发生变化，需要重新授权。",
    };
  }

  if (peer.last_error === "waiting_reconnect") {
    return {
      tone: "warning",
      label: "等待重连",
      detail: "对端掉线后，正在等待重新建立连接。",
    };
  }

  if (peer.last_error === "timeout") {
    return {
      tone: "error",
      label: "连接超时",
      detail: "上次连接请求已超时，可以重新发起。",
    };
  }

  if (peer.last_error === "no_common_caps") {
    return {
      tone: "error",
      label: "能力不匹配",
      detail: "当前设备能力组合无法建立连接。",
    };
  }

  if (isPendingPeer(peer)) {
    return {
      tone: "warning",
      label: peer.retry_enabled ? "授权等待中" : "等待授权",
      detail: pendingLabel(peer),
    };
  }

  if (peer.connected_online) {
    return {
      tone: "success",
      label: "已连接",
      detail: "远程控制链路已建立。",
    };
  }

  if (peer.discovery_online) {
    return {
      tone: "info",
      label: peer.user_initiated ? "正在连接" : "已发现",
      detail: peer.user_initiated ? "已发起连接，正在等待对端响应。" : "",
    };
  }

  return {
    tone: "muted",
    label: "当前离线",
    detail: "设备当前不在线，但仍保留历史信任关系。",
  };
};
