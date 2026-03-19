import { useEffect, useMemo, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import type { PeerInfo, RecentPeer } from "../types";
import { isPendingPeer, peerErrorLabel, screenLabel } from "../utils";

type ControllerPageProps = {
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
};

type ScreenSize = { width: number; height: number };
type ScreenPosition = { x: number; y: number };
type ScreenRect = ScreenPosition & ScreenSize;
type ViewportOffset = { x: number; y: number };
type DragState = {
  deviceId: string;
  pointerOffsetX: number;
  pointerOffsetY: number;
  startPosition: ScreenPosition;
  currentPosition: ScreenPosition;
  viewportOffset: ViewportOffset;
  moved: boolean;
};
type SnapDetails = {
  anchorId: string;
  side: "left" | "right" | "top" | "bottom";
  distance: number;
};

const LOCAL_DEVICE_ID = "__local__";
const LOCAL_DEVICE_NAME = "DESKTOP-ALPHA";
const POSITION_STORAGE_KEY = "hyperio.controller.positions.v1";
const LOCAL_SCREEN_SIZE: ScreenSize = { width: 240, height: 136 };
const SNAP_THRESHOLD = 26;
const MIN_SHARED_EDGE = 18;

const formatTimestamp = (ts: number) =>
  new Date(ts).toLocaleString([], {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });

const deviceStatus = (peer: PeerInfo) => {
  if (isPendingPeer(peer)) return { className: "pending", text: "待授权" };
  if (peer.connected_online) return { className: "online", text: "在线" };
  if (peer.discovery_online) return { className: "", text: "可连接" };
  return { className: "offline", text: "离线" };
};

const deviceSummary = (peer: PeerInfo) => {
  if (peer.last_error) return `状态：${peerErrorLabel(peer.last_error)}`;
  if (isPendingPeer(peer)) return "状态：对端已发起接入请求。";
  if (peer.connected_online) return "状态：已授权，可建立远程控制。";
  if (peer.discovery_online) return "状态：已发现，可发起连接。";
  return "状态：设备离线，保留历史信任记录。";
};

const getPeerScreenSize = (peer: PeerInfo): ScreenSize => {
  const sourceWidth = peer.screen_w ?? 1920;
  const sourceHeight = peer.screen_h ?? 1080;
  const ratio = sourceWidth / Math.max(sourceHeight, 1);
  const width = Math.max(148, Math.min(220, Math.round((sourceWidth / 1920) * 180)));
  return {
    width,
    height: Math.max(92, Math.round(width / Math.max(ratio, 0.6))),
  };
};

const getRect = (position: ScreenPosition, size: ScreenSize): ScreenRect => ({
  x: position.x,
  y: position.y,
  width: size.width,
  height: size.height,
});

const getDefaultVirtualPositions = (peers: PeerInfo[], sizes: Record<string, ScreenSize>) => {
  const gap = 28;
  const positions: Record<string, ScreenPosition> = {
    [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
  };

  let currentX = sizes[LOCAL_DEVICE_ID].width + gap;
  peers.forEach((peer) => {
    const size = sizes[peer.id];
    positions[peer.id] = {
      x: currentX,
      y: Math.round((sizes[LOCAL_DEVICE_ID].height - size.height) / 2),
    };
    currentX += size.width + gap;
  });

  return positions;
};

const readStoredPositions = (peerIds: string[]) => {
  try {
    const raw = localStorage.getItem(POSITION_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, ScreenPosition>;
    return Object.fromEntries(
      Object.entries(parsed).filter(
        ([id, value]) => peerIds.includes(id) && value && typeof value.x === "number" && typeof value.y === "number"
      )
    );
  } catch {
    return {};
  }
};

const saveStoredPositions = (positions: Record<string, ScreenPosition>) => {
  try {
    localStorage.setItem(POSITION_STORAGE_KEY, JSON.stringify(positions));
  } catch {
    // ignore
  }
};

const getViewportOffset = (
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>,
  canvasWidth: number,
  canvasHeight: number
): ViewportOffset => {
  const entries = Object.entries(positions);
  if (entries.length === 0) return { x: 0, y: 0 };

  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;

  entries.forEach(([id, position]) => {
    const size = sizes[id];
    if (!size) return;
    minX = Math.min(minX, position.x);
    minY = Math.min(minY, position.y);
    maxX = Math.max(maxX, position.x + size.width);
    maxY = Math.max(maxY, position.y + size.height);
  });

  if (!Number.isFinite(minX) || !Number.isFinite(minY) || !Number.isFinite(maxX) || !Number.isFinite(maxY)) {
    return { x: 0, y: 0 };
  }

  const layoutWidth = maxX - minX;
  const layoutHeight = maxY - minY;
  return {
    x: Math.round((canvasWidth - layoutWidth) / 2 - minX),
    y: Math.round((canvasHeight - layoutHeight) / 2 - minY),
  };
};

const clampSharedAxis = (value: number, min: number, max: number) => {
  if (min > max) return Math.round((min + max) / 2);
  return Math.round(Math.min(Math.max(value, min), max));
};

const snapAlongVerticalEdge = (candidateY: number, dragged: ScreenSize, anchor: ScreenRect) => {
  const minY = anchor.y - dragged.height + MIN_SHARED_EDGE;
  const maxY = anchor.y + anchor.height - MIN_SHARED_EDGE;
  const clamped = clampSharedAxis(candidateY, minY, maxY);
  const bottomAligned = anchor.y + anchor.height - dragged.height;

  if (Math.abs(clamped - anchor.y) <= SNAP_THRESHOLD) return anchor.y;
  if (Math.abs(clamped - bottomAligned) <= SNAP_THRESHOLD) return bottomAligned;
  return clamped;
};

const snapAlongHorizontalEdge = (candidateX: number, dragged: ScreenSize, anchor: ScreenRect) => {
  const minX = anchor.x - dragged.width + MIN_SHARED_EDGE;
  const maxX = anchor.x + anchor.width - MIN_SHARED_EDGE;
  const clamped = clampSharedAxis(candidateX, minX, maxX);
  const rightAligned = anchor.x + anchor.width - dragged.width;

  if (Math.abs(clamped - anchor.x) <= SNAP_THRESHOLD) return anchor.x;
  if (Math.abs(clamped - rightAligned) <= SNAP_THRESHOLD) return rightAligned;
  return clamped;
};

const snapPosition = (
  deviceId: string,
  position: ScreenPosition,
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>
) => {
  const draggedSize = sizes[deviceId];
  if (!draggedSize) return { position, snap: null as SnapDetails | null };

  let best: { position: ScreenPosition; snap: SnapDetails } | null = null;

  Object.entries(positions).forEach(([anchorId, anchorPosition]) => {
    if (anchorId === deviceId) return;
    const anchorSize = sizes[anchorId];
    if (!anchorSize) return;

    const anchor = getRect(anchorPosition, anchorSize);

    const candidates: Array<{ side: SnapDetails["side"]; distance: number; position: ScreenPosition }> = [
      {
        side: "left",
        distance: Math.abs(position.x - (anchor.x + anchor.width)),
        position: {
          x: anchor.x + anchor.width,
          y: snapAlongVerticalEdge(position.y, draggedSize, anchor),
        },
      },
      {
        side: "right",
        distance: Math.abs(position.x + draggedSize.width - anchor.x),
        position: {
          x: anchor.x - draggedSize.width,
          y: snapAlongVerticalEdge(position.y, draggedSize, anchor),
        },
      },
      {
        side: "top",
        distance: Math.abs(position.y - (anchor.y + anchor.height)),
        position: {
          x: snapAlongHorizontalEdge(position.x, draggedSize, anchor),
          y: anchor.y + anchor.height,
        },
      },
      {
        side: "bottom",
        distance: Math.abs(position.y + draggedSize.height - anchor.y),
        position: {
          x: snapAlongHorizontalEdge(position.x, draggedSize, anchor),
          y: anchor.y - draggedSize.height,
        },
      },
    ];

    candidates.forEach((candidate) => {
      if (candidate.distance > SNAP_THRESHOLD) return;
      if (!best || candidate.distance < best.snap.distance) {
        best = {
          position: candidate.position,
          snap: {
            anchorId,
            side: candidate.side,
            distance: candidate.distance,
          },
        };
      }
    });
  });

  return best ?? { position, snap: null };
};

const rectsOverlap = (a: ScreenRect, b: ScreenRect) =>
  a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;

const resolveOverlap = (
  deviceId: string,
  position: ScreenPosition,
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>
) => {
  const draggedSize = sizes[deviceId];
  if (!draggedSize) return position;

  let resolved = position;

  for (let i = 0; i < 8; i += 1) {
    const draggedRect = getRect(resolved, draggedSize);
    let nextPosition: ScreenPosition | null = null;
    let bestDistance = Number.POSITIVE_INFINITY;

    Object.entries(positions).forEach(([anchorId, anchorPosition]) => {
      if (anchorId === deviceId) return;
      const anchorSize = sizes[anchorId];
      if (!anchorSize) return;

      const anchorRect = getRect(anchorPosition, anchorSize);
      if (!rectsOverlap(draggedRect, anchorRect)) return;

      const candidates: ScreenPosition[] = [
        { x: anchorRect.x - draggedRect.width, y: resolved.y },
        { x: anchorRect.x + anchorRect.width, y: resolved.y },
        { x: resolved.x, y: anchorRect.y - draggedRect.height },
        { x: resolved.x, y: anchorRect.y + anchorRect.height },
      ];

      candidates.forEach((candidate) => {
        const dx = candidate.x - resolved.x;
        const dy = candidate.y - resolved.y;
        const distance = Math.abs(dx) + Math.abs(dy);
        if (distance < bestDistance) {
          bestDistance = distance;
          nextPosition = candidate;
        }
      });
    });

    if (!nextPosition) {
      return resolved;
    }

    resolved = nextPosition;
  }

  return resolved;
};

const sideLabel = (side: SnapDetails["side"]) => {
  if (side === "left") return "右侧贴靠";
  if (side === "right") return "左侧贴靠";
  if (side === "top") return "下侧贴靠";
  return "上侧贴靠";
};

export function ControllerPage(props: ControllerPageProps) {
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
  } = props;

  const canvasRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const virtualPositionsRef = useRef<Record<string, ScreenPosition>>({});
  const sizesRef = useRef<Record<string, ScreenSize>>({});
  const viewportOffsetRef = useRef<ViewportOffset>({ x: 0, y: 0 });
  const suppressClickRef = useRef<string | null>(null);

  const layoutPeers = useMemo(() => filteredPeers, [filteredPeers]);
  const sizes = useMemo<Record<string, ScreenSize>>(() => {
    const result: Record<string, ScreenSize> = {
      [LOCAL_DEVICE_ID]: LOCAL_SCREEN_SIZE,
    };
    layoutPeers.forEach((peer) => {
      result[peer.id] = getPeerScreenSize(peer);
    });
    return result;
  }, [layoutPeers]);

  const [canvasSize, setCanvasSize] = useState({ width: 820, height: 560 });
  const [virtualPositions, setVirtualPositions] = useState<Record<string, ScreenPosition>>({});
  const [selectedId, setSelectedId] = useState<string>(LOCAL_DEVICE_ID);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [hintText, setHintText] = useState("拖拽时自由移动，松开后计算贴靠，画布会自动居中。");
  const [snapState, setSnapState] = useState<Record<string, SnapDetails | null>>({});
  const [viewportOffset, setViewportOffset] = useState<ViewportOffset>({ x: 0, y: 0 });

  useEffect(() => {
    virtualPositionsRef.current = virtualPositions;
  }, [virtualPositions]);

  useEffect(() => {
    sizesRef.current = sizes;
  }, [sizes]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const updateCanvasSize = () => {
      setCanvasSize({
        width: canvas.clientWidth,
        height: canvas.clientHeight,
      });
    };

    updateCanvasSize();
    const observer = new ResizeObserver(updateCanvasSize);
    observer.observe(canvas);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const peerIds = layoutPeers.map((peer) => peer.id);
    const defaults = getDefaultVirtualPositions(layoutPeers, sizes);
    const stored = readStoredPositions(peerIds);
    setVirtualPositions({
      ...defaults,
      ...stored,
      [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
    });
    setSnapState({});
  }, [layoutPeers, sizes]);

  useEffect(() => {
    if (draggingId) return;
    const nextViewportOffset = getViewportOffset(virtualPositions, sizes, canvasSize.width, canvasSize.height);
    setViewportOffset(nextViewportOffset);
    viewportOffsetRef.current = nextViewportOffset;
  }, [canvasSize.height, canvasSize.width, draggingId, sizes, virtualPositions]);

  useEffect(() => {
    const validIds = new Set([LOCAL_DEVICE_ID, ...layoutPeers.map((peer) => peer.id)]);
    if (!validIds.has(selectedId)) {
      setSelectedId(layoutPeers[0]?.id ?? LOCAL_DEVICE_ID);
    }
  }, [layoutPeers, selectedId]);

  const renderPositions = useMemo(
    () =>
      Object.fromEntries(
        Object.entries(virtualPositions).map(([id, position]) => [
          id,
          {
            x: position.x + viewportOffset.x,
            y: position.y + viewportOffset.y,
          },
        ])
      ) as Record<string, ScreenPosition>,
    [virtualPositions, viewportOffset.x, viewportOffset.y]
  );

  const commitDrop = () => {
    const drag = dragRef.current;
    if (!drag) return;

    if (!drag.moved) {
      dragRef.current = null;
      setDraggingId(null);
      return;
    }

    const droppedPositions = {
      ...virtualPositionsRef.current,
      [drag.deviceId]: drag.currentPosition,
    };
    const resolvedPosition = resolveOverlap(drag.deviceId, drag.currentPosition, droppedPositions, sizesRef.current);
    const resolvedPositions = {
      ...droppedPositions,
      [drag.deviceId]: resolvedPosition,
    };
    const snapped = snapPosition(drag.deviceId, resolvedPosition, resolvedPositions, sizesRef.current);
    const nextPositions = {
      ...resolvedPositions,
      [drag.deviceId]: snapped.position,
      [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
    };

    setVirtualPositions(nextPositions);
    setSnapState((current) => ({
      ...current,
      [drag.deviceId]: snapped.snap,
    }));
    saveStoredPositions(Object.fromEntries(Object.entries(nextPositions).filter(([id]) => id !== LOCAL_DEVICE_ID)));
    setHintText(
      snapped.snap
        ? `已贴靠到 ${snapped.snap.anchorId}，${sideLabel(snapped.snap.side)}。`
        : "已保留当前位置。"
    );

    suppressClickRef.current = drag.deviceId;
    window.setTimeout(() => {
      if (suppressClickRef.current === drag.deviceId) {
        suppressClickRef.current = null;
      }
    }, 0);

    dragRef.current = null;
    setDraggingId(null);
  };

  useEffect(() => {
    const handleMove = (event: PointerEvent) => {
      const drag = dragRef.current;
      const canvas = canvasRef.current;
      if (!drag || !canvas) return;

      const canvasRect = canvas.getBoundingClientRect();
      const nextPosition = {
        x: Math.round(event.clientX - canvasRect.left - drag.pointerOffsetX - drag.viewportOffset.x),
        y: Math.round(event.clientY - canvasRect.top - drag.pointerOffsetY - drag.viewportOffset.y),
      };

      if (
        !drag.moved &&
        (Math.abs(nextPosition.x - drag.startPosition.x) > 3 || Math.abs(nextPosition.y - drag.startPosition.y) > 3)
      ) {
        drag.moved = true;
      }

      drag.currentPosition = nextPosition;
      setVirtualPositions((current) => ({
        ...current,
        [drag.deviceId]: nextPosition,
      }));
    };

    const handleUp = () => {
      if (!dragRef.current) return;
      commitDrop();
    };

    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
    window.addEventListener("pointercancel", handleUp);
    return () => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
      window.removeEventListener("pointercancel", handleUp);
    };
  }, []);

  const startDragging = (event: ReactPointerEvent<HTMLDivElement>, deviceId: string) => {
    const canvas = canvasRef.current;
    const size = sizes[deviceId];
    const currentPosition = virtualPositions[deviceId];
    if (!canvas || !size || !currentPosition) return;

    event.preventDefault();
    const canvasRect = canvas.getBoundingClientRect();
    const renderPosition = renderPositions[deviceId];
    if (!renderPosition) return;

    dragRef.current = {
      deviceId,
      pointerOffsetX: event.clientX - canvasRect.left - renderPosition.x,
      pointerOffsetY: event.clientY - canvasRect.top - renderPosition.y,
      startPosition: currentPosition,
      currentPosition,
      viewportOffset,
      moved: false,
    };

    event.currentTarget.setPointerCapture(event.pointerId);
    setDraggingId(deviceId);
    setSelectedId(deviceId);
    viewportOffsetRef.current = viewportOffset;
    setHintText("拖拽中自由摆放，松开后计算贴靠。");
  };

  const resetLayout = () => {
    const nextPositions = getDefaultVirtualPositions(layoutPeers, sizes);
    setVirtualPositions(nextPositions);
    setSnapState({});
    saveStoredPositions(Object.fromEntries(Object.entries(nextPositions).filter(([id]) => id !== LOCAL_DEVICE_ID)));
    setSelectedId(layoutPeers[0]?.id ?? LOCAL_DEVICE_ID);
    setHintText("已恢复默认布局。");
  };

  const handleScreenClick = (deviceId: string) => {
    if (suppressClickRef.current === deviceId) return;
    setSelectedId(deviceId);
  };

  const selectedPeer = selectedId === LOCAL_DEVICE_ID ? null : layoutPeers.find((peer) => peer.id === selectedId) ?? null;
  const selectedSnap = snapState[selectedId] ?? null;
  const selectedAnchorName =
    selectedId === LOCAL_DEVICE_ID ? "本机基准" : selectedSnap ? selectedSnap.anchorId : "自由摆放";
  const selectedSide = selectedId === LOCAL_DEVICE_ID ? "主显示器" : selectedSnap ? sideLabel(selectedSnap.side) : "未贴靠";
  const sharedEdge = selectedSnap ? `${selectedSnap.distance}px` : "--";

  return (
    <main className="layout mode-panel active">
      <aside className="panel left">
        <div className="panel-title-row">
          <div>
            <div className="panel-title">设备</div>
            <div className="panel-sub">控制端设备列表与连接动作</div>
          </div>
        </div>

        {mismatchPeers.length > 0 && (
          <div className="warning-card">
            <div className="warning-title">设备身份变化</div>
            <div className="warning-copy">证书指纹变化的设备需要重新授权。</div>
            <div className="warning-actions">
              {mismatchPeers.map((peer) => (
                <button key={peer.id} className="btn ghost tiny-btn" type="button" onClick={() => clearTrust(peer.id)}>
                  重新授权 · {peer.name}
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="device-list">
          <div className="panel-sub">
            在线 {discoveredPeers.length} 台，待处理 {pendingPeers.length} 台
          </div>

          <div className={`device-card ${selectedId === LOCAL_DEVICE_ID ? "active" : ""}`} onClick={() => setSelectedId(LOCAL_DEVICE_ID)}>
            <div className="device-head">
              <div className="device-name">{LOCAL_DEVICE_NAME}</div>
              <span className="tag online">本机</span>
            </div>
            <div className="device-meta">ID: 当前设备</div>
            <div className="device-meta">1920 x 1080 · 100%</div>
            <div className="device-actions">
              <button className="btn tiny-btn" type="button" disabled>
                当前控制端
              </button>
              <button className="btn tiny-btn ghost" type="button" onClick={resetLayout}>
                布局归位
              </button>
            </div>
          </div>

          {filteredPeers.length === 0 ? (
            <div className="empty-box">暂无设备，请确认网络与配对码一致。</div>
          ) : (
            filteredPeers.map((peer) => {
              const status = deviceStatus(peer);
              const isCollapsed = collapsed[peer.id];
              const isSelected = selectedId === peer.id;
              const isMuted = !isPendingPeer(peer) && !peer.connected_online && !peer.discovery_online;

              return (
                <div
                  className={`device-card ${isSelected ? "active" : ""} ${isMuted ? "muted" : ""}`}
                  key={peer.id}
                  onClick={() => handleScreenClick(peer.id)}
                >
                  <div className="device-head">
                    <div className="device-name">{peer.name}</div>
                    <span className={`tag ${status.className}`}>{status.text}</span>
                  </div>

                  <div className="device-meta">ID: {peer.id}</div>
                  <div className="device-meta">
                    {screenLabel(peer)} · {peer.addr}
                  </div>

                  {!isCollapsed && <div className="device-meta">{deviceSummary(peer)}</div>}

                  <div className="device-actions">
                    {isPendingPeer(peer) ? (
                      <>
                        <button className="btn tiny-btn" type="button" onClick={() => connectPeer(peer.id)}>
                          查看请求
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => toggleCollapsed(peer.id)}>
                          {isCollapsed ? "展开" : "收起"}
                        </button>
                      </>
                    ) : peer.connected_online ? (
                      <>
                        <button className="btn tiny-btn" type="button" onClick={() => disconnectPeer(peer.id)}>
                          断开
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => removePeer(peer.id)}>
                          移除
                        </button>
                      </>
                    ) : peer.discovery_online ? (
                      <>
                        <button className="btn tiny-btn" type="button" onClick={() => connectPeer(peer.id)}>
                          连接
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => toggleCollapsed(peer.id)}>
                          {isCollapsed ? "展开" : "详情"}
                        </button>
                      </>
                    ) : (
                      <>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => toggleCollapsed(peer.id)}>
                          {isCollapsed ? "展开" : "详情"}
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => removePeer(peer.id)}>
                          清除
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
            <button className="btn ghost tiny-btn" type="button" onClick={clearRecents}>
              清空
            </button>
          </div>

          {recents.length === 0 ? (
            <div className="empty-box">暂无记录。</div>
          ) : (
            <div className="history-list">
              {recents.map((peer) => {
                const current = peers.find((item) => item.id === peer.id);
                const canConnect = !!current && current.state === "discovered" && current.discovery_online;
                return (
                  <div className="history-item" key={peer.id}>
                    <div className="history-main">
                      <div className="history-name">{peer.name}</div>
                      <div className="history-meta">{peer.addr}</div>
                      <div className="history-meta">上次连接 {formatTimestamp(peer.lastSeen)}</div>
                    </div>
                    <button className="btn tiny-btn ghost" type="button" disabled={!canConnect} onClick={() => connectPeer(peer.id)}>
                      再次连接
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </aside>

      <main className="panel canvas">
        <div className="panel-title">屏幕布局</div>
        <div className="panel-sub">所有布局坐标基于虚拟屏幕；画布只负责居中显示，不改写实际布局坐标。</div>

        <div className="selection-bar">
          <div className="selection-main">
            <div className="selection-title">当前选中</div>
            <div className="selection-name">{selectedPeer?.name ?? LOCAL_DEVICE_NAME}</div>
          </div>
          <div className="selection-meta">
            <span>锚点 <strong>{selectedAnchorName}</strong></span>
            <span>状态 <strong>{selectedSide}</strong></span>
            <span>贴靠距离 <strong>{sharedEdge}</strong></span>
          </div>
        </div>

        <div className="canvas-area cross-enabled edge-enabled" ref={canvasRef}>
          <div className="grid-bg" />
          <div className="origin-tag">主显示器基准</div>

          <div
            className={`screen ${selectedId === LOCAL_DEVICE_ID ? "is-selected" : ""}`}
            data-device={LOCAL_DEVICE_ID}
            onClick={() => handleScreenClick(LOCAL_DEVICE_ID)}
            style={
              renderPositions[LOCAL_DEVICE_ID]
                ? {
                    left: renderPositions[LOCAL_DEVICE_ID].x,
                    top: renderPositions[LOCAL_DEVICE_ID].y,
                    width: LOCAL_SCREEN_SIZE.width,
                    height: LOCAL_SCREEN_SIZE.height,
                  }
                : undefined
            }
          >
            <div className="screen-index">1</div>
            <div className="screen-title">{LOCAL_DEVICE_NAME}</div>
            <div className="screen-meta">1920 x 1080</div>
            <div className="screen-badge local">主显示器</div>
          </div>

          {layoutPeers.map((peer, index) => {
            const position = renderPositions[peer.id];
            const size = sizes[peer.id];
            if (!position || !size) return null;

            return (
              <div
                className={`screen ${selectedId === peer.id ? "is-selected" : ""} ${draggingId === peer.id ? "dragging" : ""}`}
                data-device={peer.id}
                key={peer.id}
                onClick={() => handleScreenClick(peer.id)}
                onPointerDown={(event) => startDragging(event, peer.id)}
                style={{
                  left: position.x,
                  top: position.y,
                  width: size.width,
                  height: size.height,
                  zIndex: draggingId === peer.id ? 5 : index + 2,
                }}
              >
                <div className="screen-index">{index + 2}</div>
                <div className="screen-title">{peer.name}</div>
                <div className="screen-meta">{screenLabel(peer)}</div>
                <div
                  className={`screen-badge ${
                    isPendingPeer(peer) ? "pending" : !peer.connected_online && !peer.discovery_online ? "offline" : ""
                  }`}
                >
                  {isPendingPeer(peer) ? "待授权" : peer.connected_online ? "在线" : peer.discovery_online ? "可连接" : "离线"}
                </div>
              </div>
            );
          })}

          <div className="hint">{hintText}</div>
        </div>
      </main>
    </main>
  );
}
