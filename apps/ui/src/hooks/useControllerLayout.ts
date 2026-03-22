import { invoke } from "@tauri-apps/api/core";
import type { PointerEvent as ReactPointerEvent } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import { storageGet, storageSet } from "../storage";
import type {
  ScreenPosition,
  ScreenSize,
  SnapDetails,
  ViewportOffset,
} from "../components/controller/types";
import type { LocalDisplayInfo, PeerInfo, WindowStreamSession } from "../types";
import { STORAGE } from "../utils";

type ScreenRect = ScreenPosition & ScreenSize;
type ViewportTransform = {
  scale: number;
  offsetX: number;
  offsetY: number;
};
type DragState = {
  deviceId: string;
  pointerOffsetX: number;
  pointerOffsetY: number;
  startPosition: ScreenPosition;
  currentPosition: ScreenPosition;
  transform: ViewportTransform;
  moved: boolean;
};

type WindowDragState = {
  sessionId: string;
  pointerOffsetX: number;
  pointerOffsetY: number;
  currentPosition: ScreenPosition;
  transform: ViewportTransform;
};

export const LOCAL_DEVICE_ID = "__local__";
const DEFAULT_LOCAL_DISPLAY: LocalDisplayInfo = {
  name: "DESKTOP-ALPHA",
  screen_w: 1920,
  screen_h: 1080,
};

const SNAP_THRESHOLD = 120;
const MIN_SHARED_EDGE = 96;
const DEFAULT_GAP = 96;
const CANVAS_PADDING = 120;
const MAX_RENDER_SCALE = 0.5;

const getVirtualScreenSize = (
  width: number | null | undefined,
  height: number | null | undefined
): ScreenSize => ({
  width: Math.max(1, width ?? 1920),
  height: Math.max(1, height ?? 1080),
});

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
  const positions: Record<string, ScreenPosition> = {
    [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
  };

  let currentX = sizes[LOCAL_DEVICE_ID].width + DEFAULT_GAP;
  peers.forEach((peer) => {
    const size = sizes[peer.id];
    positions[peer.id] = {
      x: currentX,
      y: Math.round((sizes[LOCAL_DEVICE_ID].height - size.height) / 2),
    };
    currentX += size.width + DEFAULT_GAP;
  });

  return positions;
};

const buildPeerLayoutSignature = (
  peers: PeerInfo[],
  localDisplay: LocalDisplayInfo
) =>
  [
    `local:${localDisplay.screen_w ?? "?"}x${localDisplay.screen_h ?? "?"}`,
    ...peers.map(
      (peer) =>
        `${peer.id}:${peer.screen_w ?? "?"}x${peer.screen_h ?? "?"}:${peer.state}`
    ),
  ]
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

const getLayoutBounds = (
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>
) => {
  const entries = Object.entries(positions);
  if (entries.length === 0) {
    return { minX: 0, minY: 0, maxX: 0, maxY: 0, width: 0, height: 0 };
  }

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
    return { minX: 0, minY: 0, maxX: 0, maxY: 0, width: 0, height: 0 };
  }

  return {
    minX,
    minY,
    maxX,
    maxY,
    width: maxX - minX,
    height: maxY - minY,
  };
};

const getViewportTransform = (
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>,
  canvasWidth: number,
  canvasHeight: number
): ViewportTransform => {
  const bounds = getLayoutBounds(positions, sizes);
  if (bounds.width <= 0 || bounds.height <= 0) {
    return { scale: 1, offsetX: 0, offsetY: 0 };
  }

  const availableWidth = Math.max(1, canvasWidth - CANVAS_PADDING * 2);
  const availableHeight = Math.max(1, canvasHeight - CANVAS_PADDING * 2);
  const scale = Math.min(
    MAX_RENDER_SCALE,
    availableWidth / Math.max(bounds.width, 1),
    availableHeight / Math.max(bounds.height, 1)
  );

  return {
    scale,
    offsetX: (canvasWidth - bounds.width * scale) / 2 - bounds.minX * scale,
    offsetY: (canvasHeight - bounds.height * scale) / 2 - bounds.minY * scale,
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
        const distance =
          Math.abs(candidate.x - resolved.x) +
          Math.abs(candidate.y - resolved.y);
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

const persistControllerLayout = async (
  nextPositions: Record<string, ScreenPosition>,
  nextSnapState: Record<string, SnapDetails | null>
) => {
  const persisted = Object.fromEntries(
    Object.entries(nextPositions).filter(([id]) => id !== LOCAL_DEVICE_ID)
  );
  await storageSet(STORAGE.controllerPositions, persisted);
  await storageSet(STORAGE.controllerLayout, {
    positions: persisted,
    snaps: nextSnapState,
  });
  await invoke("set_controller_layout", { layout: persisted });
};

const computeSnapState = (
  positions: Record<string, ScreenPosition>,
  sizes: Record<string, ScreenSize>
) =>
  Object.fromEntries(
    Object.keys(positions)
      .filter((deviceId) => deviceId !== LOCAL_DEVICE_ID)
      .map((deviceId) => {
        const snapped = snapPosition(
          deviceId,
          positions[deviceId],
          positions,
          sizes
        );
        return [deviceId, snapped.snap];
      })
  ) as Record<string, SnapDetails | null>;

const getDeviceName = (
  deviceId: string,
  peers: PeerInfo[],
  localDisplay: LocalDisplayInfo
) => {
  if (deviceId === LOCAL_DEVICE_ID) return localDisplay.name;
  return peers.find((peer) => peer.id === deviceId)?.name ?? deviceId;
};

export function sideLabel(side: SnapDetails["side"]) {
  if (side === "left") return "右侧";
  if (side === "right") return "左侧";
  if (side === "top") return "下方";
  return "上方";
}

export function useControllerLayout(
  peers: PeerInfo[],
  windowSessions: WindowStreamSession[],
  moveWindowStreamSurface: (
    sessionId: string,
    x: number,
    y: number
  ) => Promise<void>
) {
  const canvasRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const windowDragRef = useRef<WindowDragState | null>(null);
  const virtualPositionsRef = useRef<Record<string, ScreenPosition>>({});
  const virtualSizesRef = useRef<Record<string, ScreenSize>>({});
  const suppressClickRef = useRef<string | null>(null);
  const appliedLayoutSignatureRef = useRef("");

  const [localDisplay, setLocalDisplay] = useState<LocalDisplayInfo>(
    DEFAULT_LOCAL_DISPLAY
  );
  const [canvasSize, setCanvasSize] = useState({ width: 820, height: 560 });
  const [virtualPositions, setVirtualPositions] = useState<
    Record<string, ScreenPosition>
  >({});
  const [selectedId, setSelectedId] = useState<string>(LOCAL_DEVICE_ID);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [draggingWindowId, setDraggingWindowId] = useState<string | null>(null);
  const [windowPreviewPositions, setWindowPreviewPositions] = useState<
    Record<string, ScreenPosition>
  >({});
  const [viewportTransform, setViewportTransform] = useState<ViewportTransform>(
    {
      scale: 1,
      offsetX: 0,
      offsetY: 0,
    }
  );
  const [hintText, setHintText] = useState(
    "拖拽设备卡片会修改虚拟显示器布局，松开后才会计算贴边关系。"
  );
  const [snapState, setSnapState] = useState<
    Record<string, SnapDetails | null>
  >({});

  useEffect(() => {
    let cancelled = false;
    void invoke<LocalDisplayInfo>("get_local_display_info")
      .then((info) => {
        if (!cancelled) {
          setLocalDisplay(info);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  const virtualSizes = useMemo<Record<string, ScreenSize>>(() => {
    const result: Record<string, ScreenSize> = {
      [LOCAL_DEVICE_ID]: getVirtualScreenSize(
        localDisplay.screen_w,
        localDisplay.screen_h
      ),
    };
    peers.forEach((peer) => {
      result[peer.id] = getVirtualScreenSize(peer.screen_w, peer.screen_h);
    });
    return result;
  }, [localDisplay.screen_h, localDisplay.screen_w, peers]);

  const peerLayoutSignature = useMemo(
    () => buildPeerLayoutSignature(peers, localDisplay),
    [localDisplay, peers]
  );

  useEffect(() => {
    if (draggingId) return;
    setViewportTransform(
      getViewportTransform(
        virtualPositions,
        virtualSizes,
        canvasSize.width,
        canvasSize.height
      )
    );
  }, [
    canvasSize.height,
    canvasSize.width,
    draggingId,
    virtualPositions,
    virtualSizes,
  ]);

  const renderPositions = useMemo(
    () =>
      Object.fromEntries(
        Object.entries(virtualPositions).map(([id, position]) => [
          id,
          {
            x: position.x * viewportTransform.scale + viewportTransform.offsetX,
            y: position.y * viewportTransform.scale + viewportTransform.offsetY,
          },
        ])
      ) as Record<string, ScreenPosition>,
    [
      virtualPositions,
      viewportTransform.offsetX,
      viewportTransform.offsetY,
      viewportTransform.scale,
    ]
  );

  const renderSizes = useMemo(
    () =>
      Object.fromEntries(
        Object.entries(virtualSizes).map(([id, size]) => [
          id,
          {
            width: size.width * viewportTransform.scale,
            height: size.height * viewportTransform.scale,
          },
        ])
      ) as Record<string, ScreenSize>,
    [virtualSizes, viewportTransform.scale]
  );

  const renderWindowSessions = useMemo(
    () =>
      windowSessions.flatMap((session) => {
        const x = windowPreviewPositions[session.session_id]?.x ?? session.x;
        const y = windowPreviewPositions[session.session_id]?.y ?? session.y;

        return Object.entries(virtualPositions)
          .filter(([deviceId]) => virtualSizes[deviceId] != null)
          .map(([deviceId, position]) => {
            const size = virtualSizes[deviceId];
            const intersectionLeft = Math.max(x, position.x);
            const intersectionTop = Math.max(y, position.y);
            const intersectionRight = Math.min(
              x + session.width,
              position.x + size.width
            );
            const intersectionBottom = Math.min(
              y + session.height,
              position.y + size.height
            );

            if (
              intersectionRight <= intersectionLeft ||
              intersectionBottom <= intersectionTop
            ) {
              return null;
            }

            const cropX = intersectionLeft - x;
            const cropY = intersectionTop - y;
            const cropWidth = intersectionRight - intersectionLeft;
            const cropHeight = intersectionBottom - intersectionTop;

            return {
              ...session,
              deviceId,
              x,
              y,
              cropX,
              cropY,
              cropWidth,
              cropHeight,
              renderX:
                intersectionLeft * viewportTransform.scale +
                viewportTransform.offsetX,
              renderY:
                intersectionTop * viewportTransform.scale +
                viewportTransform.offsetY,
              renderWidth: cropWidth * viewportTransform.scale,
              renderHeight: cropHeight * viewportTransform.scale,
              fullRenderWidth: session.width * viewportTransform.scale,
              fullRenderHeight: session.height * viewportTransform.scale,
            };
          })
          .filter(
            (
              item
            ): item is WindowStreamSession & {
              deviceId: string;
              cropX: number;
              cropY: number;
              cropWidth: number;
              cropHeight: number;
              renderX: number;
              renderY: number;
              renderWidth: number;
              renderHeight: number;
              fullRenderWidth: number;
              fullRenderHeight: number;
            } => item != null
          );
      }),
    [
      viewportTransform.offsetX,
      viewportTransform.offsetY,
      viewportTransform.scale,
      virtualPositions,
      virtualSizes,
      windowPreviewPositions,
      windowSessions,
    ]
  );

  useEffect(() => {
    virtualPositionsRef.current = virtualPositions;
  }, [virtualPositions]);

  useEffect(() => {
    virtualSizesRef.current = virtualSizes;
  }, [virtualSizes]);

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
    if (dragRef.current) return;
    if (appliedLayoutSignatureRef.current === peerLayoutSignature) return;

    const peerIds = peers.map((peer) => peer.id);
    const defaults = getDefaultVirtualPositions(peers, virtualSizes);
    let cancelled = false;

    void storageGet<{
      positions?: Record<string, ScreenPosition>;
      snaps?: Record<string, SnapDetails | null>;
    } | null>(STORAGE.controllerLayout, null).then((layoutState) => {
      if (cancelled || dragRef.current) return;

      const maybePositions = layoutState?.positions;
      if (maybePositions) {
        const filteredStored = filterStoredPositions(maybePositions, peerIds);
        const next: Record<string, ScreenPosition> = {
          [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
        };

        peerIds.forEach((peerId) => {
          next[peerId] = filteredStored[peerId] ?? defaults[peerId];
        });

        const nextSnapState = computeSnapState(next, virtualSizes);
        setVirtualPositions(next);
        setSnapState(nextSnapState);
        appliedLayoutSignatureRef.current = peerLayoutSignature;
        void persistControllerLayout(next, nextSnapState);
        return;
      }

      void storageGet<Record<string, ScreenPosition>>(
        STORAGE.controllerPositions,
        {}
      ).then((stored) => {
        if (cancelled || dragRef.current) return;

        const filteredStored = filterStoredPositions(stored, peerIds);
        const next: Record<string, ScreenPosition> = {
          [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
        };

        peerIds.forEach((peerId) => {
          next[peerId] = filteredStored[peerId] ?? defaults[peerId];
        });

        const nextSnapState = computeSnapState(next, virtualSizes);
        setVirtualPositions(next);
        setSnapState(nextSnapState);
        appliedLayoutSignatureRef.current = peerLayoutSignature;
        void persistControllerLayout(next, nextSnapState);
      });
    });

    return () => {
      cancelled = true;
    };
  }, [peerLayoutSignature, peers, virtualSizes]);

  useEffect(() => {
    const validIds = new Set([
      LOCAL_DEVICE_ID,
      ...peers.map((peer) => peer.id),
    ]);
    if (!validIds.has(selectedId)) {
      setSelectedId(peers[0]?.id ?? LOCAL_DEVICE_ID);
    }
  }, [peers, selectedId]);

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
      virtualSizesRef.current
    );
    const resolvedPositions = {
      ...droppedPositions,
      [drag.deviceId]: resolvedPosition,
    };
    const snapped = snapPosition(
      drag.deviceId,
      resolvedPosition,
      resolvedPositions,
      virtualSizesRef.current
    );
    const nextPositions = {
      ...resolvedPositions,
      [drag.deviceId]: snapped.position,
      [LOCAL_DEVICE_ID]: { x: 0, y: 0 },
    };

    const nextSnapState = computeSnapState(
      nextPositions,
      virtualSizesRef.current
    );
    setVirtualPositions(nextPositions);
    setSnapState(nextSnapState);
    void persistControllerLayout(nextPositions, nextSnapState);
    setHintText(
      snapped.snap
        ? `已贴靠到 ${getDeviceName(
            snapped.snap.anchorId,
            peers,
            localDisplay
          )} 的${sideLabel(snapped.snap.side)}。`
        : "已保留当前虚拟显示器位置。"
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
      if (!canvas) return;

      const windowDrag = windowDragRef.current;
      if (windowDrag) {
        const scale = Math.max(windowDrag.transform.scale, 0.0001);
        const canvasRect = canvas.getBoundingClientRect();
        windowDrag.currentPosition = {
          x: Math.round(
            (event.clientX -
              canvasRect.left -
              windowDrag.pointerOffsetX -
              windowDrag.transform.offsetX) /
              scale
          ),
          y: Math.round(
            (event.clientY -
              canvasRect.top -
              windowDrag.pointerOffsetY -
              windowDrag.transform.offsetY) /
              scale
          ),
        };
        setWindowPreviewPositions((current) => ({
          ...current,
          [windowDrag.sessionId]: windowDrag.currentPosition,
        }));
        return;
      }

      if (!drag) return;

      const scale = Math.max(drag.transform.scale, 0.0001);
      const canvasRect = canvas.getBoundingClientRect();
      const nextPosition = {
        x: Math.round(
          (event.clientX -
            canvasRect.left -
            drag.pointerOffsetX -
            drag.transform.offsetX) /
            scale
        ),
        y: Math.round(
          (event.clientY -
            canvasRect.top -
            drag.pointerOffsetY -
            drag.transform.offsetY) /
            scale
        ),
      };

      if (
        !drag.moved &&
        (Math.abs(nextPosition.x - drag.startPosition.x) > 6 ||
          Math.abs(nextPosition.y - drag.startPosition.y) > 6)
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
      if (windowDragRef.current) {
        const current = windowDragRef.current;
        windowDragRef.current = null;
        setDraggingWindowId(null);
        setWindowPreviewPositions((positions) => {
          const next = { ...positions };
          delete next[current.sessionId];
          return next;
        });
        void moveWindowStreamSurface(
          current.sessionId,
          current.currentPosition.x,
          current.currentPosition.y
        );
        setHintText("已更新窗口 surface 的虚拟桌面位置。");
        return;
      }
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
    const currentPosition = virtualPositions[deviceId];
    const renderPosition = renderPositions[deviceId];
    if (!canvas || !currentPosition || !renderPosition) return;

    event.preventDefault();
    const canvasRect = canvas.getBoundingClientRect();
    dragRef.current = {
      deviceId,
      pointerOffsetX: event.clientX - canvasRect.left - renderPosition.x,
      pointerOffsetY: event.clientY - canvasRect.top - renderPosition.y,
      startPosition: currentPosition,
      currentPosition,
      transform: viewportTransform,
      moved: false,
    };

    event.currentTarget.setPointerCapture(event.pointerId);
    setDraggingId(deviceId);
    setSelectedId(deviceId);
    setHintText("拖拽预览的是虚拟显示器位置，松开鼠标后才会结算贴边。");
  };

  const startWindowDragging = (
    event: ReactPointerEvent<HTMLDivElement>,
    sessionId: string,
    renderX: number,
    renderY: number,
    x: number,
    y: number
  ) => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    event.preventDefault();
    const canvasRect = canvas.getBoundingClientRect();
    windowDragRef.current = {
      sessionId,
      pointerOffsetX: event.clientX - canvasRect.left - renderX,
      pointerOffsetY: event.clientY - canvasRect.top - renderY,
      currentPosition: { x, y },
      transform: viewportTransform,
    };
    setDraggingWindowId(sessionId);
    setWindowPreviewPositions((current) => ({
      ...current,
      [sessionId]: { x, y },
    }));
    setHintText("拖拽预览的是窗口 surface 位置，松开后会写回会话矩形。");
  };

  const resetLayout = () => {
    const nextPositions = getDefaultVirtualPositions(peers, virtualSizes);
    const nextSnapState = computeSnapState(nextPositions, virtualSizes);
    setVirtualPositions(nextPositions);
    setSnapState(nextSnapState);
    setSelectedId(peers[0]?.id ?? LOCAL_DEVICE_ID);
    setHintText("已恢复默认虚拟显示器布局。");
    void persistControllerLayout(nextPositions, nextSnapState);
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
        ? getDeviceName(selectedSnap.anchorId, peers, localDisplay)
        : "自由摆放";
  const selectedSide = draggingId
    ? "未结算"
    : selectedId === LOCAL_DEVICE_ID
      ? "主显示器"
      : selectedSnap
        ? sideLabel(selectedSnap.side)
        : "未贴边";
  const sharedEdge = draggingId
    ? "--"
    : getSharedEdgeLength(
        selectedId,
        selectedSnap,
        virtualPositions,
        virtualSizes
      );

  return {
    canvasRef,
    localDisplay,
    sizes: renderSizes,
    renderPositions,
    viewportOffset: {
      x: viewportTransform.offsetX,
      y: viewportTransform.offsetY,
    } as ViewportOffset,
    selectedId,
    draggingId,
    hintText,
    selectedPeer,
    selectedAnchorName,
    selectedSide,
    sharedEdge,
    renderWindowSessions,
    draggingWindowId,
    resetLayout,
    handleScreenClick,
    startDragging,
    startWindowDragging,
  };
}
