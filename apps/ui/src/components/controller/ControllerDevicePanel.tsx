import { useState } from "react";
import { LOCAL_DEVICE_ID } from "../../hooks/useControllerLayout";
import type { LocalDisplayInfo, PeerInfo } from "../../types";
import { isPendingPeer, screenLabel } from "../../utils";
import { useToast } from "../ToastProvider";

type ControllerDevicePanelProps = {
  pendingPeers: PeerInfo[];
  discoveredPeers: PeerInfo[];
  mismatchPeers: PeerInfo[];
  clearTrust: (peerId: string) => void;
  peers: PeerInfo[];
  connectPeer: (peerId: string) => void;
  filteredPeers: PeerInfo[];
  collapsed: Record<string, boolean>;
  toggleCollapsed: (peerId: string) => void;
  disconnectPeer: (peerId: string) => void;
  removePeer: (peerId: string) => void;
  localDisplay: LocalDisplayInfo;
  selectedId: string;
  onSelect: (deviceId: string) => void;
};

const deviceStatus = (peer: PeerInfo) => {
  if (isPendingPeer(peer)) return { className: "pending", text: "待授权" };
  if (peer.connected_online) return { className: "online", text: "在线" };
  if (peer.discovery_online) return { className: "", text: "可连接" };
  return { className: "offline", text: "" };
};

const deviceActionLabel = (
  peer: PeerInfo,
  isCollapsed: boolean,
  isBusy: boolean
) => {
  if (isPendingPeer(peer)) {
    return {
      primary: isBusy ? "处理中..." : "查看请求",
      secondary: isCollapsed ? "展开" : "收起",
    };
  }

  if (peer.connected_online) {
    return {
      primary: isBusy ? "处理中..." : "断开",
      secondary: isBusy ? "处理中..." : "移除",
    };
  }

  if (peer.discovery_online) {
    return {
      primary: isBusy ? "连接中..." : "连接",
      secondary: isCollapsed ? "展开" : "详情",
    };
  }

  return {
    primary: isCollapsed ? "展开" : "详情",
    secondary: isBusy ? "处理中..." : "清除",
  };
};

export function ControllerDevicePanel(props: ControllerDevicePanelProps) {
  const {
    pendingPeers,
    mismatchPeers,
    clearTrust,
    connectPeer,
    filteredPeers,
    collapsed,
    toggleCollapsed,
    disconnectPeer,
    removePeer,
    localDisplay,
    selectedId,
    onSelect,
  } = props;
  const { showToast } = useToast();
  const [busyPeerId, setBusyPeerId] = useState<string | null>(null);

  const onlineCount = filteredPeers.filter(
    (peer) => peer.connected_online
  ).length;

  const runPeerAction = async (
    peer: PeerInfo,
    action: () => void | Promise<void>,
    messages: { success: string; error: string }
  ) => {
    setBusyPeerId(peer.id);
    try {
      await action();
      showToast({ tone: "success", message: messages.success });
    } catch {
      showToast({ tone: "error", message: messages.error });
    } finally {
      setBusyPeerId((current) => (current === peer.id ? null : current));
    }
  };

  return (
    <aside className="panel left controller-device-panel">
      <div className="panel-title-row">
        <div>
          <div className="panel-title">设备</div>
          <div className="panel-sub">控制端设备与连接状态总览。</div>
        </div>
      </div>

      <div className="device-summary-bar">
        <div className="device-summary-chip">
          <strong>{filteredPeers.length + 1}</strong>
          <span>布局设备</span>
        </div>
        <div className="device-summary-chip">
          <strong>{onlineCount}</strong>
          <span>在线对端</span>
        </div>
        <div className="device-summary-chip warning">
          <strong>{pendingPeers.length}</strong>
          <span>待处理</span>
        </div>
      </div>

      {mismatchPeers.length > 0 ? (
        <div className="warning-card">
          <div className="warning-title">设备身份已变化</div>
          <div className="warning-copy">
            证书指纹发生变化的设备需要重新授权后才能继续使用。
          </div>
          <div className="warning-actions">
            {mismatchPeers.map((peer) => (
              <button
                key={peer.id}
                className="btn ghost tiny-btn"
                type="button"
                disabled={busyPeerId === peer.id}
                onClick={() =>
                  void runPeerAction(peer, () => clearTrust(peer.id), {
                    success: `已清除 ${peer.name} 的信任记录。`,
                    error: `清除 ${peer.name} 的信任记录失败。`,
                  })
                }
              >
                {busyPeerId === peer.id
                  ? "处理中..."
                  : `重新授权 · ${peer.name}`}
              </button>
            ))}
          </div>
        </div>
      ) : null}

      <div className="device-list">
        <div
          className={`device-card device-card-local ${selectedId === LOCAL_DEVICE_ID ? "active" : ""}`}
          onClick={() => onSelect(LOCAL_DEVICE_ID)}
        >
          <div className="device-card-top">
            <div className="device-title-stack">
              <div className="device-name">{localDisplay.name}</div>
            </div>
            <span className="tag online">本机</span>
          </div>

          <div className="device-facts">
            <div className="device-fact device-fact-id">
              <span className="device-fact-label">编号</span>
              <span className="device-fact-value">当前设备</span>
            </div>
            <div className="device-fact device-fact-screen">
              <span className="device-fact-label">分辨率</span>
              <span className="device-fact-value">
                {localDisplay.screen_w ?? 1920} x{" "}
                {localDisplay.screen_h ?? 1080}
              </span>
            </div>
          </div>
        </div>

        {filteredPeers.length === 0 ? (
          <div className="empty-box">
            暂无设备，请确认网络环境和配对码一致。
          </div>
        ) : (
          filteredPeers.map((peer) => {
            const status = deviceStatus(peer);
            const isCollapsed = collapsed[peer.id];
            const isSelected = selectedId === peer.id;
            const isMuted =
              !isPendingPeer(peer) &&
              !peer.connected_online &&
              !peer.discovery_online;
            const isBusy = busyPeerId === peer.id;
            const actionLabel = deviceActionLabel(peer, isCollapsed, isBusy);

            return (
              <div
                className={`device-card ${isSelected ? "active" : ""} ${isMuted ? "muted" : ""}`}
                key={peer.id}
                onClick={() => onSelect(peer.id)}
              >
                <div className="device-card-top">
                  <div className="device-title-stack">
                    <div className="device-name">{peer.name}</div>
                  </div>
                  {status.text ? (
                    <span className={`tag ${status.className}`}>
                      {status.text}
                    </span>
                  ) : null}
                </div>

                <div className="device-facts">
                  <div className="device-fact device-fact-id">
                    <span className="device-fact-label">编号</span>
                    <span className="device-fact-value">{peer.id}</span>
                  </div>
                  <div className="device-fact device-fact-screen">
                    <span className="device-fact-label">屏幕</span>
                    <span className="device-fact-value">
                      {screenLabel(peer)}
                    </span>
                  </div>
                  <div className="device-fact device-fact-wide">
                    <span className="device-fact-label">地址</span>
                    <span className="device-fact-value">{peer.addr}</span>
                  </div>
                </div>

                <div className="device-actions">
                  {isPendingPeer(peer) ? (
                    <>
                      <button
                        className="btn tiny-btn"
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          showToast({
                            tone: "success",
                            message: `${peer.name} 正在等待对端确认授权。`,
                          })
                        }
                      >
                        {actionLabel.primary}
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() => toggleCollapsed(peer.id)}
                      >
                        {actionLabel.secondary}
                      </button>
                    </>
                  ) : peer.connected_online ? (
                    <>
                      <button
                        className="btn tiny-btn"
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          void runPeerAction(
                            peer,
                            () => disconnectPeer(peer.id),
                            {
                              success: `已断开 ${peer.name}。`,
                              error: `断开 ${peer.name} 失败。`,
                            }
                          )
                        }
                      >
                        {actionLabel.primary}
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          void runPeerAction(peer, () => removePeer(peer.id), {
                            success: `已移除 ${peer.name}。`,
                            error: `移除 ${peer.name} 失败。`,
                          })
                        }
                      >
                        {actionLabel.secondary}
                      </button>
                    </>
                  ) : peer.discovery_online ? (
                    <>
                      <button
                        className="btn tiny-btn"
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          void runPeerAction(peer, () => connectPeer(peer.id), {
                            success: `已向 ${peer.name} 发起连接请求。`,
                            error: `连接 ${peer.name} 失败。`,
                          })
                        }
                      >
                        {actionLabel.primary}
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() => toggleCollapsed(peer.id)}
                      >
                        {actionLabel.secondary}
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() => toggleCollapsed(peer.id)}
                      >
                        {actionLabel.primary}
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          void runPeerAction(peer, () => removePeer(peer.id), {
                            success: `已清除 ${peer.name}。`,
                            error: `清除 ${peer.name} 失败。`,
                          })
                        }
                      >
                        {actionLabel.secondary}
                      </button>
                    </>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
}
