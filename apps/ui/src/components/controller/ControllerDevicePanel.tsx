import { useState } from "react";
import { LOCAL_DEVICE_ID } from "../../hooks/useControllerLayout";
import type { LocalDisplayInfo, PeerInfo, RecentPeer } from "../../types";
import { useToast } from "../ToastProvider";
import {
  formatTimestamp,
  isPendingPeer,
  peerConnectionState,
  peerErrorLabel,
  screenLabel,
} from "../../utils";

type ControllerDevicePanelProps = {
  pendingPeers: PeerInfo[];
  discoveredPeers: PeerInfo[];
  mismatchPeers: PeerInfo[];
  clearTrust: (peerId: string) => void;
  recents: RecentPeer[];
  peers: PeerInfo[];
  clearRecents: () => void;
  connectPeer: (peerId: string) => void;
  filteredPeers: PeerInfo[];
  collapsed: Record<string, boolean>;
  toggleCollapsed: (peerId: string) => void;
  disconnectPeer: (peerId: string) => void;
  removePeer: (peerId: string) => void;
  localDisplay: LocalDisplayInfo;
  selectedId: string;
  onSelect: (deviceId: string) => void;
  resetLayout: () => void;
};

const deviceStatus = (peer: PeerInfo) => {
  if (isPendingPeer(peer)) return { className: "pending", text: "待授权" };
  if (peer.connected_online) return { className: "online", text: "在线" };
  if (peer.discovery_online) return { className: "", text: "可连接" };
  return { className: "offline", text: "离线" };
};

const deviceSummary = (peer: PeerInfo) => {
  if (peer.last_error) return `状态：${peerErrorLabel(peer.last_error)}`;
  if (isPendingPeer(peer)) return "状态：对端已发起接入请求，等待本机处理。";
  if (peer.connected_online) return "状态：已完成授权，可以建立远程控制。";
  if (peer.discovery_online) return "状态：设备已发现，可以发起连接。";
  return "状态：设备当前离线，但仍保留历史信任记录。";
};

export function ControllerDevicePanel(props: ControllerDevicePanelProps) {
  const {
    pendingPeers,
    discoveredPeers,
    mismatchPeers,
    clearTrust,
    recents,
    peers,
    clearRecents,
    connectPeer,
    filteredPeers,
    collapsed,
    toggleCollapsed,
    disconnectPeer,
    removePeer,
    localDisplay,
    selectedId,
    onSelect,
    resetLayout,
  } = props;
  const { showToast } = useToast();
  const [busyPeerId, setBusyPeerId] = useState<string | null>(null);

  const runPeerAction = async (
    peer: PeerInfo | RecentPeer,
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
    <aside className="panel left">
      <div className="panel-title-row">
        <div>
          <div className="panel-title">设备</div>
          <div className="panel-sub">控制端设备列表与连接动作。</div>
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
        <div className="panel-sub">
          已发现 {discoveredPeers.length} 台，待处理 {pendingPeers.length} 台
        </div>

        <div
          className={`device-card ${selectedId === LOCAL_DEVICE_ID ? "active" : ""}`}
          onClick={() => onSelect(LOCAL_DEVICE_ID)}
        >
          <div className="device-head">
            <div className="device-name">{localDisplay.name}</div>
            <span className="tag online">本机</span>
          </div>
          <div className="device-meta">设备编号：当前设备</div>
          <div className="device-meta">
            {localDisplay.screen_w ?? 1920} x {localDisplay.screen_h ?? 1080} ·
            100%
          </div>
          <div className="device-actions">
            <button className="btn tiny-btn" type="button" disabled>
              当前控制端
            </button>
            <button
              className="btn tiny-btn ghost"
              type="button"
              onClick={resetLayout}
            >
              布局归位
            </button>
          </div>
        </div>

        {filteredPeers.length === 0 ? (
          <div className="empty-box">
            暂无设备，请确认网络环境和配对码一致。
          </div>
        ) : (
          filteredPeers.map((peer) => {
            const status = deviceStatus(peer);
            const connection = peerConnectionState(peer);
            const isCollapsed = collapsed[peer.id];
            const isSelected = selectedId === peer.id;
            const isMuted =
              !isPendingPeer(peer) &&
              !peer.connected_online &&
              !peer.discovery_online;
            const isBusy = busyPeerId === peer.id;

            return (
              <div
                className={`device-card ${isSelected ? "active" : ""} ${isMuted ? "muted" : ""}`}
                key={peer.id}
                onClick={() => onSelect(peer.id)}
              >
                <div className="device-head">
                  <div className="device-name">{peer.name}</div>
                  <span className={`tag ${status.className}`}>
                    {status.text}
                  </span>
                </div>

                <div className="device-meta">设备编号：{peer.id}</div>
                <div className="device-meta">
                  {screenLabel(peer)} · {peer.addr}
                </div>

                <div className={`connection-state ${connection.tone}`}>
                  <div className="connection-state-label">
                    {connection.label}
                  </div>
                  <div className="connection-state-detail">
                    {connection.detail}
                  </div>
                </div>

                {!isCollapsed ? (
                  <div className="device-meta">{deviceSummary(peer)}</div>
                ) : null}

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
                        查看请求
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() => toggleCollapsed(peer.id)}
                      >
                        {isCollapsed ? "展开" : "收起"}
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
                        {isBusy ? "处理中..." : "断开"}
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
                        {isBusy ? "处理中..." : "移除"}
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
                        {isBusy ? "连接中..." : "连接"}
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={isBusy}
                        onClick={() => toggleCollapsed(peer.id)}
                      >
                        {isCollapsed ? "展开" : "详情"}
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
                        {isCollapsed ? "展开" : "详情"}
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
                        {isBusy ? "处理中..." : "清除"}
                      </button>
                    </>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>

      <div className="recent-section">
        <div className="section-inline-head">
          <div className="history-title">最近设备</div>
          <button
            className="btn ghost tiny-btn"
            type="button"
            onClick={clearRecents}
          >
            清空
          </button>
        </div>

        {recents.length === 0 ? (
          <div className="empty-box">暂无记录。</div>
        ) : (
          <div className="history-list">
            {recents.map((peer) => {
              const current = peers.find((item) => item.id === peer.id);
              const canConnect =
                !!current &&
                current.state === "discovered" &&
                current.discovery_online;
              const isBusy = busyPeerId === peer.id;

              return (
                <div className="history-item" key={peer.id}>
                  <div className="history-main">
                    <div className="history-name">{peer.name}</div>
                    <div className="history-meta">{peer.addr}</div>
                    <div className="history-meta">
                      上次连接 {formatTimestamp(peer.lastSeen)}
                    </div>
                  </div>
                  <button
                    className="btn tiny-btn ghost"
                    type="button"
                    disabled={!canConnect || isBusy}
                    onClick={() =>
                      current
                        ? void runPeerAction(
                            current,
                            () => connectPeer(current.id),
                            {
                              success: `已再次向 ${current.name} 发起连接请求。`,
                              error: `重新连接 ${current.name} 失败。`,
                            }
                          )
                        : undefined
                    }
                  >
                    {isBusy ? "连接中..." : "再次连接"}
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </aside>
  );
}
