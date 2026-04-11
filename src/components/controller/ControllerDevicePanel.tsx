import { useEffect, useState } from "react";
import { LOCAL_DEVICE_ID } from "../../hooks/useControllerLayout";
import type {
  LocalDisplayInfo,
  PeerInfo,
  StreamableWindowInfo,
  WindowFrameResource,
  WindowStreamEvent,
  WindowStreamSession,
} from "../../types";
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
  streamableWindows: StreamableWindowInfo[];
  streamSessions: WindowStreamSession[];
  streamPreviews: Record<string, WindowFrameResource>;
  streamEvents: Record<string, WindowStreamEvent[]>;
  streamLoading: boolean;
  openWindowStream: (window: StreamableWindowInfo) => Promise<void>;
  closeWindowStream: (sessionId: string) => Promise<void>;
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

const SLOW_FIRST_FRAME_MS = 400;

const eventTone = (event: WindowStreamEvent) => {
  if (event.event === "failed") return "danger";
  if (event.event === "fallback") return "warning";
  if (event.event === "recovered") return "success";
  if (event.event === "first_frame" && /latency_ms=(\d+)/.test(event.message)) {
    const latency = Number(event.message.match(/latency_ms=(\d+)/)?.[1] ?? 0);
    return latency > SLOW_FIRST_FRAME_MS ? "warning" : "success";
  }
  return "neutral";
};

const eventIsAnomalous = (event: WindowStreamEvent) => {
  if (
    event.event === "failed" ||
    event.event === "fallback" ||
    event.event === "recovered"
  ) {
    return true;
  }
  if (event.event === "first_frame") {
    const latency = Number(event.message.match(/latency_ms=(\d+)/)?.[1] ?? 0);
    return latency > SLOW_FIRST_FRAME_MS;
  }
  return false;
};

const capturePathLabel = (session: WindowStreamSession) => {
  if (session.capture_backend === "windows_graphics_capture") {
    return "WGC";
  }
  if (session.capture_backend === "gdi_compat") {
    return "GDI fallback";
  }
  return "metadata_only / no video";
};

const sessionAwaitingFirstFrame = (session: WindowStreamSession) =>
  session.stream_state === "starting" &&
  session.frame_count === 0 &&
  !session.preview_available &&
  session.first_frame_latency_ms == null;

const sessionHasAnomaly = (
  session: WindowStreamSession,
  events: WindowStreamEvent[]
) =>
  session.stream_state === "failed" ||
  session.capture_backend === "metadata_only" ||
  (!session.preview_available && !sessionAwaitingFirstFrame(session)) ||
  session.consecutive_fallback_count > 0 ||
  (session.first_frame_latency_ms != null &&
    session.first_frame_latency_ms > SLOW_FIRST_FRAME_MS) ||
  events.some(eventIsAnomalous);

const sessionSeverity = (
  session: WindowStreamSession,
  events: WindowStreamEvent[]
) => {
  if (session.stream_state === "failed") return 3;
  if (session.consecutive_fallback_count > 0) return 2;
  if (
    (session.first_frame_latency_ms != null &&
      session.first_frame_latency_ms > SLOW_FIRST_FRAME_MS) ||
    events.some(eventIsAnomalous)
  ) {
    return 1;
  }
  return 0;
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
    streamableWindows,
    streamSessions,
    streamPreviews,
    streamEvents,
    streamLoading,
    openWindowStream,
    closeWindowStream,
  } = props;
  const { showToast } = useToast();
  const [busyPeerId, setBusyPeerId] = useState<string | null>(null);
  const [previewNowMs, setPreviewNowMs] = useState(() => Date.now());
  const [onlyAnomalies, setOnlyAnomalies] = useState(true);
  const [expandedSessions, setExpandedSessions] = useState<
    Record<string, boolean>
  >({});
  const sortedStreamSessions = [...streamSessions].sort((left, right) => {
    const leftEvents = streamEvents[left.session_id] ?? [];
    const rightEvents = streamEvents[right.session_id] ?? [];
    const severityDiff =
      sessionSeverity(right, rightEvents) - sessionSeverity(left, leftEvents);
    if (severityDiff !== 0) {
      return severityDiff;
    }
    const fallbackDiff =
      right.consecutive_fallback_count - left.consecutive_fallback_count;
    if (fallbackDiff !== 0) {
      return fallbackDiff;
    }
    return (right.last_frame_ts_ms ?? 0) - (left.last_frame_ts_ms ?? 0);
  });
  const failedSessionCount = streamSessions.filter(
    (session) => session.stream_state === "failed"
  ).length;
  const fallbackSessionCount = streamSessions.filter(
    (session) => session.consecutive_fallback_count > 0
  ).length;
  const noVideoSessionCount = streamSessions.filter(
    (session) =>
      session.capture_backend === "metadata_only" ||
      (!session.preview_available && !sessionAwaitingFirstFrame(session))
  ).length;
  const slowFirstFrameCount = streamSessions.filter(
    (session) =>
      session.first_frame_latency_ms != null &&
      session.first_frame_latency_ms > SLOW_FIRST_FRAME_MS
  ).length;
  const stableSessionCount = streamSessions.filter((session) => {
    const events = streamEvents[session.session_id] ?? [];
    return !sessionHasAnomaly(session, events);
  }).length;

  const onlineCount = filteredPeers.filter(
    (peer) => peer.connected_online
  ).length;

  useEffect(() => {
    const id = window.setInterval(() => {
      setPreviewNowMs(Date.now());
    }, 1000);
    return () => window.clearInterval(id);
  }, []);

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
              <button
                className="btn ghost tiny-btn"
                type="button"
                onClick={() => setOnlyAnomalies((current) => !current)}
              >
                {onlyAnomalies ? "仅异常事件" : "全部事件"}
              </button>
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

        <div className="stream-panel">
          <div className="panel-title-row">
            <div>
              <div className="panel-title">窗口流化</div>
              <div className="panel-sub">
                默认优先 WGC；当前机器不支持时会自动回退到 GDI 预览。
              </div>
            </div>
          </div>

          <div className="stream-section">
            <div className="stream-section-head">
              <span className="device-section-note">
                {streamLoading
                  ? "正在刷新窗口列表"
                  : `可流化窗口 ${streamableWindows.length}`}
              </span>
              <div className="stream-summary-bar">
                <span className="stream-session-badge danger">
                  failed {failedSessionCount}
                </span>
                <span className="stream-session-badge warning">
                  fallback {fallbackSessionCount}
                </span>
                <span className="stream-session-badge warning">
                  no-video {noVideoSessionCount}
                </span>
                <span className="stream-session-badge warning">
                  slow-first {slowFirstFrameCount}
                </span>
                <span className="stream-session-badge">
                  stable {stableSessionCount}
                </span>
              </div>
            </div>

            {streamableWindows.length === 0 ? (
              <div className="empty-box">当前没有可流化的桌面窗口。</div>
            ) : (
              <div className="stream-window-list">
                {streamableWindows.slice(0, 8).map((window) => (
                  <div className="stream-window-card" key={window.window_id}>
                    <div className="stream-window-main">
                      <div className="device-name">{window.title}</div>
                      <div className="device-meta">
                        {window.app_name} · {window.width} x {window.height}
                      </div>
                    </div>
                    <button
                      className="btn tiny-btn"
                      type="button"
                      onClick={() =>
                        void runPeerAction(
                          {
                            id: window.window_id,
                            name: window.title,
                          } as PeerInfo,
                          () => openWindowStream(window),
                          {
                            success: `已创建 ${window.title} 的流化会话。`,
                            error: `打开 ${window.title} 的流化会话失败。`,
                          }
                        )
                      }
                    >
                      打开流
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="stream-section">
            <div className="stream-section-head">
              <span className="device-section-note">
                当前会话 {streamSessions.length}
              </span>
            </div>

            {streamSessions.length === 0 ? (
              <div className="empty-box">还没有打开任何窗口流会话。</div>
            ) : (
              <div className="stream-window-list">
                {sortedStreamSessions.map((session) => (
                  <div className="stream-window-card" key={session.session_id}>
                    {streamPreviews[session.session_id] ? (
                      <img
                        className="stream-window-preview"
                        src={streamPreviews[session.session_id].data_url}
                        alt={session.title}
                        draggable={false}
                      />
                    ) : null}
                    <div className="stream-window-main">
                      <div className="device-name">{session.title}</div>
                      <div className="device-meta">
                        {session.app_name} · {session.width} x {session.height}{" "}
                        · {session.stream_state}
                      </div>
                      <div className="stream-session-toolbar">
                        {sessionHasAnomaly(
                          session,
                          streamEvents[session.session_id] ?? []
                        ) ? (
                          <span className="stream-session-badge warning">
                            异常
                          </span>
                        ) : (
                          <span className="stream-session-badge">稳定</span>
                        )}
                        <button
                          className="btn ghost tiny-btn"
                          type="button"
                          onClick={() =>
                            setExpandedSessions((current) => ({
                              ...current,
                              [session.session_id]: !(
                                current[session.session_id] ??
                                sessionHasAnomaly(
                                  session,
                                  streamEvents[session.session_id] ?? []
                                )
                              ),
                            }))
                          }
                        >
                          {(expandedSessions[session.session_id] ??
                          sessionHasAnomaly(
                            session,
                            streamEvents[session.session_id] ?? []
                          ))
                            ? "收起诊断"
                            : "展开诊断"}
                        </button>
                      </div>
                      {(expandedSessions[session.session_id] ??
                      sessionHasAnomaly(
                        session,
                        streamEvents[session.session_id] ?? []
                      )) ? (
                        <>
                          <div className="device-meta">
                            帧数 {session.frame_count}
                            {session.last_frame_ts_ms
                              ? ` · 最近帧 ${new Date(session.last_frame_ts_ms).toLocaleTimeString()}`
                              : ""}
                          </div>
                          <div className="device-meta">
                            源窗口 {session.source_x}, {session.source_y}
                            {session.minimized ? " · 已最小化" : ""}
                          </div>
                          <div className="device-meta">
                            帧格式 {session.pixel_format} · 数据{" "}
                            {session.bytes_len} B
                          </div>
                          <div className="device-meta">
                            Provider {session.capture_provider} 路 Effective{" "}
                            {session.effective_capture_provider}
                          </div>
                          <div className="device-meta">
                            Capture path {capturePathLabel(session)} · Backend{" "}
                            {session.capture_backend}
                          </div>
                          <div className="device-meta">
                            Capture
                            {session.first_frame_latency_ms != null
                              ? ` first ${session.first_frame_latency_ms} ms`
                              : " first pending"}
                            {session.last_capture_duration_ms != null
                              ? ` 路 last ${session.last_capture_duration_ms} ms`
                              : ""}
                            {session.last_capture_started_at_ms
                              ? ` 路 start ${new Date(session.last_capture_started_at_ms).toLocaleTimeString()}`
                              : ""}
                          </div>
                          {session.first_frame_latency_ms != null &&
                          session.first_frame_latency_ms >
                            SLOW_FIRST_FRAME_MS ? (
                            <div className="device-meta stream-warning-text">
                              Slow first frame {session.first_frame_latency_ms}{" "}
                              ms
                            </div>
                          ) : null}
                          <div className="device-meta">
                            Diagnostics fallback-streak{" "}
                            {session.consecutive_fallback_count}
                            {session.last_capture_error
                              ? ` 路 last ${session.last_capture_error}`
                              : ""}
                          </div>
                          <div className="device-meta">
                            Preview{" "}
                            {session.preview_available
                              ? session.preview_updated_at_ms &&
                                previewNowMs - session.preview_updated_at_ms <=
                                  2000
                                ? "live"
                                : "stale"
                              : "empty"}
                            {session.preview_updated_at_ms
                              ? ` 路 ${new Date(session.preview_updated_at_ms).toLocaleTimeString()}`
                              : ""}
                          </div>
                          {sessionAwaitingFirstFrame(session) ? (
                            <div className="device-meta">
                              Waiting for the first frame. The session is still
                              warming up.
                            </div>
                          ) : null}
                          {!session.preview_available &&
                          !sessionAwaitingFirstFrame(session) ? (
                            <div className="device-meta stream-warning-text">
                              当前会话没有视频预览
                              {session.last_capture_error
                                ? `：${session.last_capture_error}`
                                : session.fallback_reason
                                  ? `：${session.fallback_reason}`
                                  : "，已落入 metadata_only 或仍未拿到有效帧。"}
                            </div>
                          ) : null}
                          {session.fallback_reason ? (
                            <div className="device-meta">
                              Fallback {session.fallback_reason}
                            </div>
                          ) : null}
                          {streamEvents[session.session_id]?.length ? (
                            <div className="stream-event-list">
                              {(onlyAnomalies
                                ? streamEvents[session.session_id].filter(
                                    eventIsAnomalous
                                  )
                                : streamEvents[session.session_id]
                              )
                                .slice(-4)
                                .map((event, index) => (
                                  <div
                                    className={`stream-event-chip ${eventTone(event)}`}
                                    key={`${event.ts_ms}-${event.event}-${index}`}
                                    title={event.message}
                                  >
                                    <span className="stream-event-time">
                                      {new Date(
                                        event.ts_ms
                                      ).toLocaleTimeString()}
                                    </span>
                                    <span className="stream-event-name">
                                      {event.event}
                                    </span>
                                    <span className="stream-event-message">
                                      {event.message}
                                    </span>
                                  </div>
                                ))}
                            </div>
                          ) : null}
                        </>
                      ) : null}
                    </div>
                    <button
                      className="btn tiny-btn ghost"
                      type="button"
                      onClick={() =>
                        void runPeerAction(
                          {
                            id: session.session_id,
                            name: session.title,
                          } as PeerInfo,
                          () => closeWindowStream(session.session_id),
                          {
                            success: `已关闭 ${session.title} 的流化会话。`,
                            error: `关闭 ${session.title} 的流化会话失败。`,
                          }
                        )
                      }
                    >
                      关闭
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </aside>
  );
}
