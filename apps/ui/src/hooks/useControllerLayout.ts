import type { PointerEvent as ReactPointerEvent } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import { storageGet, storageSet } from "../storage";
import type {
  ScreenPosition,
  ScreenSize,
  SnapDetails,
  ViewportOffset,
} from "../components/controller/types";
import type { PeerInfo } from "../types";
import { STORAGE } from "../utils";

type ScreenRect = ScreenPosition & ScreenSize;
type DragState = {
  deviceId: string;
  pointerOffsetX: number;
  pointerOffsetY: number;
  startPosition: ScreenPosition;
  currentPosition: ScreenPosition;
  viewportOffset: ViewportOffset;
  moved: boolean;
};

export const LOCAL_DEVICE_ID = "__local__";
export const LOCAL_DEVICE_NAME = "DESKTOP-ALPHA";

const LOCAL_SCREEN_SIZE: ScreenSize = { width: 240, height: 136 };
const SNAP_THRESHOLD = 26;
const MIN_SHARED_EDGE = 18;

const getPeerScreenSize = (peer: PeerInfo): ScreenSize => {
  const sourceWidth = peer.screen_w ?? 1920;
  const sourceHeight = peer.screen_h ?? 1080;
  const ratio = sourceWidth / Math.max(sourceHeight, 1);
  const width = Math.max(
    148,
    Math.min(220, Math.round((sourceWidth / 1920) * 180))
  );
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

const getDefaultVirtualPositions = (
  peers: PeerInfo[],
  sizes: Record<string, ScreenSize>
) => {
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

const buildPeerLayoutSignature = (peers: PeerInfo[]) =>
  peers
    .map(
      (peer) =>
        `${peer.id}:${peer.screen_w ?? "?"}x${peer.screen_h ?? "?"}:${peer.state}`
    )
    .sort()
    .join("|");

const filterStoredPositions = (
  positions: unknown,
  peerIds: string[]
): Record<string, ScreenPosition> => {
  if (!positions || typeof positions !== "object" || Array.isArray(positions)) {
    return {};
  }

  return Object.fromEntries(
    Object.entries(positions).filter(
      ([id, value]) =>
        peerIds.includes(id) &&
        value &&
        typeof value === "object" &&
        typeof (value as ScreenPosition).x === "number" &&
        typeof (value as ScreenPosition).y === "number"
    )
  );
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

  if (
    !Number.isFinite(minX) ||
    !Number.isFinite(minY) ||
    !Number.isFinite(maxX) ||
    !Number.isFinite(maxY)
  ) {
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

const snapAlongVerticalEdge = (
  candidateY: number,
  dragged: ScreenSize,
  anchor: ScreenRect
) => {
  const minY = anchor.y - dragged.height + MIN_SHARED_EDGE;
  const maxY = anchor.y + anchor.height - MIN_SHARED_EDGE;
  const clamped = clampSharedAxis(candidateY, minY, maxY);
  const bottomAligned = anchor.y + anchor.height - dragged.height;

  if (Math.abs(clamped - anchor.y) <= SNAP_THRESHOLD) return anchor.y;
  if (Math.abs(clamped - bottomAligned) <= SNAP_THRESHOLD) return bottomAligned;
  return clamped;
};

const snapAlongHorizontalEdge = (
  candidateX: number,
  dragged: ScreenSize,
  anchor: ScreenRect
) => {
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

    const candidates: Array<{
      side: SnapDetails["side"];
      distance: number;
      position: ScreenPosition;
    }> = [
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
  a.x < b.x + b.width &&
  a.x + a.width > b.x &&
  a.y < b.y + b.height &&
  a.y + a.height > b.y;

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

    if (!nextPosition) return resolved;
    resolved = nextPosition;
  }

  return resolved;
};

const getSharedEdgeLength = (
  deviceId: string,
  snap: SnapDetails | null,
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>
) => {
  if (!snap) return "--";

  const currentPosition = positions[deviceId];
  const anchorPosition = positions[snap.anchorId];
  const currentSize = sizes[deviceId];
  const anchorSize = sizes[snap.anchorId];
  if (!currentPosition || !anchorPosition || !currentSize || !anchorSize) {
    return "--";
  }

  const current = getRect(currentPosition, currentSize);
  const anchor = getRect(anchorPosition, anchorSize);

  if (snap.side === "left" || snap.side === "right") {
    const overlap =
      Math.min(current.y + current.height, anchor.y + anchor.height) -
      Math.max(current.y, anchor.y);
    return `${Math.max(0, overlap)} px`;
  }

  const overlap =
    Math.min(current.x + current.width, anchor.x + anchor.width) -
    Math.max(current.x, anchor.x);
  return `${Math.max(0, overlap)} px`;
};

const getDeviceName = (deviceId: string, peers: PeerInfo[]) => {
  if (deviceId === LOCAL_DEVICE_ID) return LOCAL_DEVICE_NAME;
  return peers.find((peer) => peer.id === deviceId)?.name ?? deviceId;
};

export function sideLabel(side: SnapDetails["side"]) {
  if (side === "left") return "右侧";
  if (side === "right") return "左侧";
  if (side === "top") return "下方";
  return "上方";
}

export function useControllerLayout(peers: PeerInfo[]) {
  const canvasRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const virtualPositionsRef = useRef<Record<string, ScreenPosition>>({});
  const sizesRef = useRef<Record<string, ScreenSize>>({});
  const suppressClickRef = useRef<string | null>(null);
  const appliedLayoutSignatureRef = useRef<string>("");

  const sizes = useMemo<Record<string, ScreenSize>>(() => {
    const result: Record<string, ScreenSize> = {
      [LOCAL_DEVICE_ID]: LOCAL_SCREEN_SIZE,
    };
    peers.forEach((peer) => {
      result[peer.id] = getPeerScreenSize(peer);
    });
    return result;
  }, [peers]);
  const peerLayoutSignature = useMemo(
    () => buildPeerLayoutSignature(peers),
    [peers]
  );

  const [canvasSize, setCanvasSize] = useState({ width: 820, height: 560 });
  const [virtualPositions, setVirtualPositions] = useState<
    Record<string, ScreenPosition>
  >({});
  const [selectedId, setSelectedId] = useState<string>(LOCAL_DEVICE_ID);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [hintText, setHintText] = useState(
    "拖拽设备卡片可以自由摆放，松开后才会开始计算吸附关系。"
  );
  const [snapState, setSnapState] = useState<
    Record<string, SnapDetails | null>
  >({});
  const [viewportOffset, setViewportOffset] = useState<ViewportOffset>({
    x: 0,
    y: 0,
  });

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
      setCanvasSize({ width: canvas.clientWidth, height: canvas.clientHeight });
    };

    updateCanvasSize();
    const observer = new ResizeObserver(updateCanvasSize);
    observer.observe(canvas);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (dragRef.current) {
      return;
    }
    if (appliedLayoutSignatureRef.current === peerLayoutSignature) {
      return;
    }

    const peerIds = peers.map((peer) => peer.id);
    const defaults = getDefaultVirtualPositions(peers, sizes);
    let cancelled = false;

    void storageGet<Record<string, ScreenPosition>>(
      STORAGE.controllerPositions,
      {}
    ).then((stored) => {
      if (cancelled || dragRef.current) {
        return;
      }

      const filteredStored = filterStoredPositions(stored, peerIds);

      setVirtualPositions((current) => {
        const next: Record<string, ScreenPosition> = {
          [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
        };

        peerIds.forEach((peerId) => {
          next[peerId] =
            current[peerId] ?? filteredStored[peerId] ?? defaults[peerId];
        });

        return next;
      });
      setSnapState((current) =>
        Object.fromEntries(
          Object.entries(current).filter(([peerId]) => peerIds.includes(peerId))
        )
      );
      appliedLayoutSignatureRef.current = peerLayoutSignature;
    });

    return () => {
      cancelled = true;
    };
  }, [peerLayoutSignature, peers, sizes]);

  useEffect(() => {
    if (draggingId) return;
    setViewportOffset(
      getViewportOffset(
        virtualPositions,
        sizes,
        canvasSize.width,
        canvasSize.height
      )
    );
  }, [
    canvasSize.height,
    canvasSize.width,
    draggingId,
    sizes,
    virtualPositions,
  ]);

  useEffect(() => {
    const validIds = new Set([
      LOCAL_DEVICE_ID,
      ...peers.map((peer) => peer.id),
    ]);
    if (!validIds.has(selectedId)) {
      setSelectedId(peers[0]?.id ?? LOCAL_DEVICE_ID);
    }
  }, [peers, selectedId]);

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
    const resolvedPosition = resolveOverlap(
      drag.deviceId,
      drag.currentPosition,
      droppedPositions,
      sizesRef.current
    );
    const resolvedPositions = {
      ...droppedPositions,
      [drag.deviceId]: resolvedPosition,
    };
    const snapped = snapPosition(
      drag.deviceId,
      resolvedPosition,
      resolvedPositions,
      sizesRef.current
    );
    const nextPositions = {
      ...resolvedPositions,
      [drag.deviceId]: snapped.position,
      [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
    };

    setVirtualPositions(nextPositions);
    setSnapState((current) => ({ ...current, [drag.deviceId]: snapped.snap }));
    void storageSet(
      STORAGE.controllerPositions,
      Object.fromEntries(
        Object.entries(nextPositions).filter(([id]) => id !== LOCAL_DEVICE_ID)
      )
    );
    setHintText(
      snapped.snap
        ? `已贴靠到 ${getDeviceName(snapped.snap.anchorId, peers)} 的${sideLabel(
            snapped.snap.side
          )}。`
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
        x: Math.round(
          event.clientX -
            canvasRect.left -
            drag.pointerOffsetX -
            drag.viewportOffset.x
        ),
        y: Math.round(
          event.clientY -
            canvasRect.top -
            drag.pointerOffsetY -
            drag.viewportOffset.y
        ),
      };

      if (
        !drag.moved &&
        (Math.abs(nextPosition.x - drag.startPosition.x) > 3 ||
          Math.abs(nextPosition.y - drag.startPosition.y) > 3)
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
  });

  const startDragging = (
    event: ReactPointerEvent<HTMLDivElement>,
    deviceId: string
  ) => {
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
    setHintText("拖拽中只预览位置，松开鼠标后才会开始计算吸附。");
  };

  const resetLayout = () => {
    const nextPositions = getDefaultVirtualPositions(peers, sizes);
    setVirtualPositions(nextPositions);
    setSnapState({});
    void storageSet(
      STORAGE.controllerPositions,
      Object.fromEntries(
        Object.entries(nextPositions).filter(([id]) => id !== LOCAL_DEVICE_ID)
      )
    );
    setSelectedId(peers[0]?.id ?? LOCAL_DEVICE_ID);
    setHintText("已恢复默认布局。");
  };

  const handleScreenClick = (deviceId: string) => {
    if (suppressClickRef.current === deviceId) return;
    setSelectedId(deviceId);
  };

  const selectedPeer =
    selectedId === LOCAL_DEVICE_ID
      ? null
      : (peers.find((peer) => peer.id === selectedId) ?? null);
  const selectedSnap = draggingId ? null : (snapState[selectedId] ?? null);
  const selectedAnchorName = draggingId
    ? "拖拽中"
    : selectedId === LOCAL_DEVICE_ID
      ? "本机基准"
      : selectedSnap
        ? getDeviceName(selectedSnap.anchorId, peers)
        : "自由摆放";
  const selectedSide = draggingId
    ? "未计算"
    : selectedId === LOCAL_DEVICE_ID
      ? "主显示器"
      : selectedSnap
        ? sideLabel(selectedSnap.side)
        : "未贴边";
  const sharedEdge = draggingId
    ? "--"
    : getSharedEdgeLength(selectedId, selectedSnap, virtualPositions, sizes);

  return {
    canvasRef,
    sizes,
    renderPositions,
    selectedId,
    draggingId,
    hintText,
    selectedPeer,
    selectedAnchorName,
    selectedSide,
    sharedEdge,
    resetLayout,
    handleScreenClick,
    startDragging,
  };
}
