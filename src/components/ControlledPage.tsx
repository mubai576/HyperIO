import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  LocalDisplayInfo,
  PeerInfo,
  RecentPeer,
  RemoteWindowStreamSurface,
} from "../types";
import { useToast } from "./ToastProvider";

const CAP_INPUT = 1 << 0;
const CAP_CLIPBOARD = 1 << 1;
const CAP_FILE = 1 << 2;
const CAP_STREAM = 1 << 3;
const CAP_NATIVE_PLAYBACK = 1 << 4;
const HISTORY_PAGE_SIZE = 4;

type CapabilityItem = {
  key: string;
  label: string;
  icon: string;
};

const visibleSizeForSurface = (surface: RemoteWindowStreamSurface) => {
  const safeFrameWidth = Math.max(surface.frame_width, 1);
  const safeFrameHeight = Math.max(surface.frame_height, 1);
  return {
    width: Math.max(1, (surface.width * surface.crop_width) / safeFrameWidth),
    height: Math.max(
      1,
      (surface.height * surface.crop_height) / safeFrameHeight
    ),
  };
};

const previewDisplaySize = (
  localDisplay: LocalDisplayInfo,
  surfaces: RemoteWindowStreamSurface[]
) => {
  const fallbackWidth = Math.max(1, localDisplay.screen_w ?? 1920);
  const fallbackHeight = Math.max(1, localDisplay.screen_h ?? 1080);

  if (surfaces.length === 0) {
    return { width: fallbackWidth, height: fallbackHeight };
  }

  let maxRight = 0;
  let maxBottom = 0;
  for (const surface of surfaces) {
    const visible = visibleSizeForSurface(surface);
    maxRight = Math.max(maxRight, surface.x + visible.width);
    maxBottom = Math.max(maxBottom, surface.y + visible.height);
  }

  return {
    width: Math.max(fallbackWidth, maxRight),
    height: Math.max(fallbackHeight, maxBottom),
  };
};

type ControlledPageProps = {
  pendingPeers: PeerInfo[];
  connectedPeers: PeerInfo[];
  controlledHistory: RecentPeer[];
  remoteWindowStreams: RemoteWindowStreamSurface[];
  allowPeer: (peerId: string) => Promise<void>;
  denyPeer: (peerId: string) => Promise<void>;
  disconnectPeer: (peerId: string) => Promise<void>;
  removeRecent: (peerId: string) => void;
};

const formatTimestamp = (ts: number) =>
  new Date(ts).toLocaleString([], {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });

const pendingStatusText = (peer: PeerInfo) => {
  if (!peer.retry_enabled) {
    return "等待授权。允许后，对端即可开始控制当前设备。";
  }

  const attempt = Math.min((peer.retry_count ?? 0) + 1, 5);
  return `等待授权，第 ${attempt}/5 次重试。允许后，对端即可开始控制当前设备。`;
};

const capabilityItems = (peer: PeerInfo): CapabilityItem[] => {
  const items: CapabilityItem[] = [];

  if (peer.caps & CAP_INPUT) {
    items.push({ key: "input", label: "键鼠控制", icon: "⌖" });
  }
  if (peer.caps & CAP_CLIPBOARD) {
    items.push({ key: "clipboard", label: "剪贴板同步", icon: "⧉" });
  }
  if (peer.caps & CAP_FILE) {
    items.push({ key: "file", label: "文件传输", icon: "⇅" });
  }
  if (peer.caps & CAP_STREAM) {
    items.push({ key: "stream", label: "画面流化", icon: "▣" });
  }
  if (peer.caps & CAP_NATIVE_PLAYBACK) {
    items.push({
      key: "native-playback",
      label: "Native Playback",
      icon: "HD",
    });
  }

  return items.length > 0
    ? items
    : [{ key: "basic", label: "基础连接", icon: "•" }];
};

export function ControlledPage({
  pendingPeers,
  connectedPeers,
  controlledHistory,
  remoteWindowStreams,
  allowPeer,
  denyPeer,
  disconnectPeer,
  removeRecent,
}: ControlledPageProps) {
  const { showToast } = useToast();
  const stageRef = useRef<HTMLDivElement | null>(null);
  const [localDisplay, setLocalDisplay] = useState<LocalDisplayInfo>({
    name: "Local",
    screen_w: 1920,
    screen_h: 1080,
  });
  const [stageSize, setStageSize] = useState({ width: 680, height: 382 });
  const [selectedRequestId, setSelectedRequestId] = useState<string | null>(
    null
  );
  const [selectedConnectedId, setSelectedConnectedId] = useState<string | null>(
    null
  );
  const [selectedHistoryId, setSelectedHistoryId] = useState<string | null>(
    null
  );
  const [historyPage, setHistoryPage] = useState(0);
  const [requestBusyId, setRequestBusyId] = useState<string | null>(null);
  const [connectedBusyId, setConnectedBusyId] = useState<string | null>(null);
  const [historyBusyId, setHistoryBusyId] = useState<string | null>(null);

  useEffect(() => {
    if (pendingPeers.length === 0) {
      setSelectedRequestId(null);
      return;
    }

    const exists = pendingPeers.some((peer) => peer.id === selectedRequestId);
    if (!exists) {
      setSelectedRequestId(pendingPeers[0]?.id ?? null);
    }
  }, [pendingPeers, selectedRequestId]);

  useEffect(() => {
    if (connectedPeers.length === 0) {
      setSelectedConnectedId(null);
      return;
    }

    const exists = connectedPeers.some(
      (peer) => peer.id === selectedConnectedId
    );
    if (!exists) {
      setSelectedConnectedId(connectedPeers[0]?.id ?? null);
    }
  }, [connectedPeers, selectedConnectedId]);

  useEffect(() => {
    if (controlledHistory.length === 0) {
      setSelectedHistoryId(null);
      setHistoryPage(0);
      return;
    }

    setSelectedHistoryId((current) =>
      current && controlledHistory.some((peer) => peer.id === current)
        ? current
        : null
    );
  }, [controlledHistory]);

  const activeRequest = useMemo(
    () =>
      pendingPeers.find((peer) => peer.id === selectedRequestId) ??
      pendingPeers[0] ??
      null,
    [pendingPeers, selectedRequestId]
  );

  const activeConnectedPeer = useMemo(
    () =>
      connectedPeers.find((peer) => peer.id === selectedConnectedId) ??
      connectedPeers[0] ??
      null,
    [connectedPeers, selectedConnectedId]
  );

  const selectedHistory = useMemo(
    () =>
      controlledHistory.find((peer) => peer.id === selectedHistoryId) ?? null,
    [controlledHistory, selectedHistoryId]
  );

  const historyPageCount = useMemo(
    () => Math.max(1, Math.ceil(controlledHistory.length / HISTORY_PAGE_SIZE)),
    [controlledHistory.length]
  );

  useEffect(() => {
    setHistoryPage((current) => Math.min(current, historyPageCount - 1));
  }, [historyPageCount]);

  const pagedHistory = useMemo(
    () =>
      controlledHistory.slice(
        historyPage * HISTORY_PAGE_SIZE,
        historyPage * HISTORY_PAGE_SIZE + HISTORY_PAGE_SIZE
      ),
    [controlledHistory, historyPage]
  );

  const requestBusy = activeRequest
    ? requestBusyId === activeRequest.id
    : requestBusyId != null;
  const connectedBusy = activeConnectedPeer
    ? connectedBusyId === activeConnectedPeer.id
    : connectedBusyId != null;
  const hasConnectedPeer = activeConnectedPeer != null;
  const { width: displayWidth, height: displayHeight } = useMemo(
    () => previewDisplaySize(localDisplay, remoteWindowStreams),
    [localDisplay, remoteWindowStreams]
  );
  const previewScaleX = stageSize.width / Math.max(displayWidth, 1);
  const previewScaleY = stageSize.height / Math.max(displayHeight, 1);

  useEffect(() => {
    let cancelled = false;

    void invoke<LocalDisplayInfo>("get_local_display_info")
      .then((next) => {
        if (!cancelled) {
          setLocalDisplay(next);
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const stage = stageRef.current;
    if (!stage) {
      return;
    }

    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) {
        return;
      }
      setStageSize({
        width: entry.contentRect.width,
        height: entry.contentRect.height,
      });
    });
    observer.observe(stage);

    return () => {
      observer.disconnect();
    };
  }, []);

  const handleAllow = async () => {
    if (!activeRequest) return;

    setRequestBusyId(activeRequest.id);
    try {
      await allowPeer(activeRequest.id);
      showToast({
        tone: "success",
        message: `已允许 ${activeRequest.name} 接入当前设备。`,
      });
    } catch {
      showToast({
        tone: "error",
        message: `允许 ${activeRequest.name} 接入失败。`,
      });
    } finally {
      setRequestBusyId(null);
    }
  };

  const handleDeny = async () => {
    if (!activeRequest) return;

    setRequestBusyId(activeRequest.id);
    try {
      await denyPeer(activeRequest.id);
      showToast({
        tone: "success",
        message: `已拒绝 ${activeRequest.name} 的接入请求。`,
      });
    } catch {
      showToast({
        tone: "error",
        message: `拒绝 ${activeRequest.name} 的接入请求失败。`,
      });
    } finally {
      setRequestBusyId(null);
    }
  };

  const handleDisconnect = async () => {
    if (!activeConnectedPeer) return;

    setConnectedBusyId(activeConnectedPeer.id);
    try {
      await disconnectPeer(activeConnectedPeer.id);
      showToast({
        tone: "success",
        message: `已断开 ${activeConnectedPeer.name} 的当前连接。`,
      });
    } catch {
      showToast({
        tone: "error",
        message: `断开 ${activeConnectedPeer.name} 的连接失败。`,
      });
    } finally {
      setConnectedBusyId(null);
    }
  };

  const handleRemoveRecent = async (peer: RecentPeer) => {
    setHistoryBusyId(peer.id);
    try {
      removeRecent(peer.id);
      showToast({
        tone: "success",
        message: `已清除 ${peer.name} 的历史记录。`,
      });
      setSelectedHistoryId((current) => (current === peer.id ? null : current));
    } finally {
      setHistoryBusyId(null);
    }
  };

  return (
    <main className="controlled-shell mode-panel active">
      <section className="controlled-preview">
        {remoteWindowStreams.length > 0 ? (
          <div className="remote-stream-layer">
            <div
              className="remote-stream-stage"
              ref={stageRef}
              style={{
                aspectRatio: `${displayWidth} / ${displayHeight}`,
              }}
            >
              <div className="remote-stream-grid" />
              {remoteWindowStreams.map((surface) => {
                const safeFrameWidth = Math.max(surface.frame_width, 1);
                const safeFrameHeight = Math.max(surface.frame_height, 1);
                const logicalVisibleWidth =
                  visibleSizeForSurface(surface).width;
                const logicalVisibleHeight =
                  visibleSizeForSurface(surface).height;
                const logicalCropOffsetX =
                  (surface.width * surface.crop_x) / safeFrameWidth;
                const logicalCropOffsetY =
                  (surface.height * surface.crop_y) / safeFrameHeight;

                return (
                  <div
                    className="remote-stream-window"
                    key={surface.session_id}
                    style={{
                      left: surface.x * previewScaleX,
                      top: surface.y * previewScaleY,
                      width: logicalVisibleWidth * previewScaleX,
                      height: logicalVisibleHeight * previewScaleY,
                    }}
                  >
                    {surface.preview_data_url ? (
                      <img
                        className="remote-stream-window-image"
                        src={surface.preview_data_url}
                        alt={surface.title}
                        draggable={false}
                        style={{
                          width: surface.width * previewScaleX,
                          height: surface.height * previewScaleY,
                          transform: `translate(${-logicalCropOffsetX * previewScaleX}px, ${-logicalCropOffsetY * previewScaleY}px)`,
                        }}
                      />
                    ) : (
                      <div className="remote-stream-empty">No preview</div>
                    )}
                    <div className="remote-stream-window-bar">
                      <span>{surface.app_name}</span>
                      <span>{surface.title}</span>
                    </div>
                  </div>
                );
              })}
            </div>
            {remoteWindowStreams.map((surface) => (
              <div
                className="remote-stream-surface"
                key={`${surface.session_id}-meta`}
              >
                <div className="remote-stream-bar">
                  <span>{surface.app_name}</span>
                  <span>
                    {surface.crop_width} x {surface.crop_height}
                  </span>
                  <span>
                    crop {surface.crop_x},{surface.crop_y}
                  </span>
                  <span>{surface.playback_state.active_path}</span>
                  <span>{surface.playback_state.negotiated_codec}</span>
                  <span>{surface.playback_state.native_encoder_state}</span>
                  <span>
                    {surface.playback_state.native_playback_ready
                      ? "playback ready"
                      : `playback ${
                          surface.playback_state.native_playback_reason ??
                          "not_ready"
                        }`}
                  </span>
                  <span>
                    {surface.transport_stats.render_fps.toFixed(1)} fps
                  </span>
                  <span>{surface.stream_state}</span>
                </div>
              </div>
            ))}
          </div>
        ) : null}

        <div className="controlled-header">
          <div>
            <div className="panel-title">被控端</div>
          </div>
          {activeRequest ? (
            <div className="controlled-badge">{`待处理 ${pendingPeers.length}`}</div>
          ) : null}
        </div>

        <div
          className={`controlled-card ${
            !activeRequest && !hasConnectedPeer ? "controlled-card-empty" : ""
          }`}
        >
          {activeRequest ? (
            <>
              {pendingPeers.length > 1 ? (
                <div className="request-queue">
                  {pendingPeers.map((peer, index) => (
                    <button
                      key={peer.id}
                      className={`request-queue-item ${
                        activeRequest.id === peer.id ? "active" : ""
                      }`}
                      type="button"
                      disabled={requestBusyId != null}
                      onClick={() => setSelectedRequestId(peer.id)}
                    >
                      <span className="request-queue-index">{index + 1}</span>
                      <span className="request-queue-name">{peer.name}</span>
                    </button>
                  ))}
                </div>
              ) : null}

              <div className="controlled-request">
                <div className="request-head">
                  <div className="request-title-group">
                    <div className="request-eyebrow">当前请求</div>
                    <div className="request-title">
                      {activeRequest.name} 请求控制此设备
                    </div>
                  </div>
                  <div className="request-status-chip">
                    {requestBusy ? "处理中" : "等待确认"}
                  </div>
                </div>

                <div className="request-info-grid">
                  <div className="request-info-card">
                    <div className="request-info-label">来源地址</div>
                    <div className="request-info-value">
                      {activeRequest.addr}
                    </div>
                  </div>
                  <div className="request-info-card">
                    <div className="request-info-label">设备编号</div>
                    <div className="request-info-value">{activeRequest.id}</div>
                  </div>
                </div>
              </div>

              <div className="request-section">
                <div className="request-capabilities">
                  {capabilityItems(activeRequest).map((item) => (
                    <div className="request-capability-card" key={item.key}>
                      <span
                        className="request-capability-icon"
                        aria-hidden="true"
                      >
                        {item.icon}
                      </span>
                      <span className="request-capability-label">
                        {item.label}
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              <div className="request-tip-card">
                <div className="request-tip-title">确认前提示</div>
                <div className="request-tip">
                  {pendingStatusText(activeRequest)}
                </div>
              </div>

              <div className="controlled-actions request-actions">
                <button
                  className="btn ghost"
                  type="button"
                  disabled={requestBusy}
                  onClick={() => void handleDeny()}
                >
                  {requestBusy ? "处理中..." : "拒绝"}
                </button>
                <button
                  className="btn"
                  type="button"
                  disabled={requestBusy}
                  onClick={() => void handleAllow()}
                >
                  {requestBusy ? "处理中..." : "允许"}
                </button>
              </div>
            </>
          ) : hasConnectedPeer ? (
            <>
              {connectedPeers.length > 1 ? (
                <div className="request-queue">
                  {connectedPeers.map((peer, index) => (
                    <button
                      key={peer.id}
                      className={`request-queue-item ${
                        activeConnectedPeer?.id === peer.id ? "active" : ""
                      }`}
                      type="button"
                      onClick={() => setSelectedConnectedId(peer.id)}
                    >
                      <span className="request-queue-index">{index + 1}</span>
                      <span className="request-queue-name">{peer.name}</span>
                    </button>
                  ))}
                </div>
              ) : null}

              <div className="controlled-request connected-request">
                <div className="request-head">
                  <div className="request-title-group">
                    <div className="request-eyebrow">当前连接</div>
                    <div className="request-title">
                      {activeConnectedPeer.name} 正在连接当前设备
                    </div>
                  </div>
                  <div className="connection-live-chip">连接中</div>
                </div>

                <div className="request-info-grid">
                  <div className="request-info-card">
                    <div className="request-info-label">对端地址</div>
                    <div className="request-info-value">
                      {activeConnectedPeer.addr}
                    </div>
                  </div>
                  <div className="request-info-card">
                    <div className="request-info-label">设备编号</div>
                    <div className="request-info-value">
                      {activeConnectedPeer.id}
                    </div>
                  </div>
                </div>
              </div>

              <div className="request-section">
                <div className="request-capabilities">
                  {capabilityItems(activeConnectedPeer).map((item) => (
                    <div className="request-capability-card" key={item.key}>
                      <span
                        className="request-capability-icon"
                        aria-hidden="true"
                      >
                        {item.icon}
                      </span>
                      <span className="request-capability-label">
                        {item.label}
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              <div className="controlled-actions request-actions">
                <button
                  className="btn danger request-danger-btn"
                  type="button"
                  disabled={connectedBusy}
                  onClick={() => void handleDisconnect()}
                >
                  {connectedBusy ? "处理中..." : "终止连接"}
                </button>
              </div>
            </>
          ) : (
            <div className="empty-box large controlled-empty-state">
              当前没有等待处理的控制请求。
            </div>
          )}
        </div>

        <div className="connected-history">
          <div className="section-inline-head">
            <div className="history-title">连接过的设备</div>
            <div className="history-meta">共 {controlledHistory.length} 条</div>
          </div>

          <div className="connected-history-body">
            {controlledHistory.length === 0 ? (
              <div className="empty-box connected-history-empty">
                暂无历史记录。
              </div>
            ) : (
              <>
                <div className="history-list">
                  {pagedHistory.map((peer) => {
                    const isBusy = historyBusyId === peer.id;

                    return (
                      <div className="history-item" key={peer.id}>
                        <div className="history-main">
                          <div className="history-inline-head">
                            <div className="history-name">{peer.name}</div>
                            <div className="history-inline-side">
                              <div className="history-meta history-inline-addr">
                                {peer.addr}
                              </div>
                              <div className="history-meta history-inline-time">
                                上次连接 {formatTimestamp(peer.lastSeen)}
                              </div>
                            </div>
                          </div>
                        </div>
                        <div className="device-actions">
                          <button
                            className="btn tiny-btn ghost"
                            type="button"
                            disabled={isBusy}
                            onClick={() => setSelectedHistoryId(peer.id)}
                          >
                            历史连接记录
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>

                {historyPageCount > 1 ? (
                  <div className="history-pagination">
                    <button
                      className="btn tiny-btn ghost"
                      type="button"
                      disabled={historyPage === 0}
                      onClick={() =>
                        setHistoryPage((current) => Math.max(0, current - 1))
                      }
                    >
                      上一页
                    </button>
                    <div className="history-page-indicator">
                      {historyPage + 1} / {historyPageCount}
                    </div>
                    <button
                      className="btn tiny-btn ghost"
                      type="button"
                      disabled={historyPage >= historyPageCount - 1}
                      onClick={() =>
                        setHistoryPage((current) =>
                          Math.min(historyPageCount - 1, current + 1)
                        )
                      }
                    >
                      下一页
                    </button>
                  </div>
                ) : null}
              </>
            )}
          </div>
        </div>
      </section>

      {selectedHistory ? (
        <div
          className="modal-backdrop"
          role="dialog"
          aria-modal="true"
          aria-labelledby="history-record-title"
          onClick={() => setSelectedHistoryId(null)}
        >
          <div className="modal" onClick={(event) => event.stopPropagation()}>
            <div className="modal-title" id="history-record-title">
              历史连接记录
            </div>
            <div className="modal-body">
              <div className="history-record-line">
                <strong>设备名称：</strong>
                {selectedHistory.name}
              </div>
              <div className="history-record-line">
                <strong>地址：</strong>
                {selectedHistory.addr}
              </div>
              <div className="history-record-line">
                <strong>设备编号：</strong>
                {selectedHistory.id}
              </div>
              <div className="history-record-line">
                <strong>上次连接：</strong>
                {formatTimestamp(selectedHistory.lastSeen)}
              </div>
            </div>
            <div className="action-row right">
              <button
                className="btn ghost"
                type="button"
                disabled={historyBusyId === selectedHistory.id}
                onClick={() => setSelectedHistoryId(null)}
              >
                关闭
              </button>
              <button
                className="btn ghost"
                type="button"
                disabled={historyBusyId === selectedHistory.id}
                onClick={() => void handleRemoveRecent(selectedHistory)}
              >
                {historyBusyId === selectedHistory.id
                  ? "处理中..."
                  : "移除记录"}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </main>
  );
}
