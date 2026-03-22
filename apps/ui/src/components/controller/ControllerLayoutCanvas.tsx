import type { PointerEvent as ReactPointerEvent, Ref } from "react";
import { LOCAL_DEVICE_ID } from "../../hooks/useControllerLayout";
import type {
  LocalDisplayInfo,
  PeerInfo,
  WindowFrameResource,
  WindowStreamSession,
} from "../../types";
import { isPendingPeer, screenLabel } from "../../utils";
import type { ScreenPosition, ScreenSize } from "./types";

type ControllerLayoutCanvasProps = {
  peers: PeerInfo[];
  localDisplay: LocalDisplayInfo;
  sizes: Record<string, ScreenSize>;
  renderPositions: Record<string, ScreenPosition>;
  selectedId: string;
  draggingId: string | null;
  hintText: string;
  selectedName: string;
  selectedAnchorName: string;
  selectedSide: string;
  sharedEdge: string;
  windowSessions: Array<
    WindowStreamSession & {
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
    }
  >;
  windowPreviews: Record<string, WindowFrameResource>;
  draggingWindowId: string | null;
  canvasRef: Ref<HTMLDivElement>;
  onSelect: (deviceId: string) => void;
  onResetLayout: () => void;
  onPointerDown: (
    event: ReactPointerEvent<HTMLDivElement>,
    deviceId: string
  ) => void;
  onWindowPointerDown: (
    event: ReactPointerEvent<HTMLDivElement>,
    sessionId: string,
    renderX: number,
    renderY: number,
    x: number,
    y: number
  ) => void;
};

export function ControllerLayoutCanvas(props: ControllerLayoutCanvasProps) {
  const {
    peers,
    localDisplay,
    sizes,
    renderPositions,
    selectedId,
    draggingId,
    hintText,
    selectedName,
    selectedAnchorName,
    selectedSide,
    sharedEdge,
    windowSessions,
    windowPreviews,
    draggingWindowId,
    canvasRef,
    onSelect,
    onResetLayout,
    onPointerDown,
    onWindowPointerDown,
  } = props;

  return (
    <main className="panel canvas">
      <div className="panel-title">屏幕布局</div>

      <div className="canvas-toolbar">
        <div className="legend">
          <span className="legend-dot primary" />
          主显示器
        </div>
        <div className="legend">
          <span className="legend-dot crossing" />
          贴边连接
        </div>
        <div className="canvas-copy">
          初始布局会自动居中。拖拽时仅预览位置，松开后才会结算吸附关系。
        </div>
      </div>

      <div className="selection-bar">
        <div className="selection-main">
          <div className="selection-title">当前选中</div>
          <div className="selection-name">{selectedName}</div>
        </div>
        <div className="selection-meta">
          <span>
            锚点 <strong>{selectedAnchorName}</strong>
          </span>
          <span>
            位置 <strong>{selectedSide}</strong>
          </span>
          <span>
            共边长度 <strong>{sharedEdge}</strong>
          </span>
        </div>
      </div>

      <div className="canvas-area cross-enabled edge-enabled" ref={canvasRef}>
        <div className="grid-bg" />
        <button
          className="origin-tag origin-action"
          type="button"
          onClick={onResetLayout}
        >
          重置布局
        </button>

        <div
          className={`screen ${selectedId === LOCAL_DEVICE_ID ? "is-selected" : ""}`}
          data-device={LOCAL_DEVICE_ID}
          onClick={() => onSelect(LOCAL_DEVICE_ID)}
          style={
            renderPositions[LOCAL_DEVICE_ID] && sizes[LOCAL_DEVICE_ID]
              ? {
                  left: renderPositions[LOCAL_DEVICE_ID].x,
                  top: renderPositions[LOCAL_DEVICE_ID].y,
                  width: sizes[LOCAL_DEVICE_ID].width,
                  height: sizes[LOCAL_DEVICE_ID].height,
                }
              : undefined
          }
        >
          <div className="screen-index">1</div>
          <div className="screen-title">{localDisplay.name}</div>
          <div className="screen-meta">
            {localDisplay.screen_w ?? 1920} x {localDisplay.screen_h ?? 1080}
          </div>
          <div className="screen-badge local">主显示器</div>
        </div>

        {peers.map((peer, index) => {
          const position = renderPositions[peer.id];
          const size = sizes[peer.id];
          if (!position || !size) return null;

          return (
            <div
              className={`screen ${selectedId === peer.id ? "is-selected" : ""} ${draggingId === peer.id ? "dragging" : ""}`}
              data-device={peer.id}
              key={peer.id}
              onClick={() => onSelect(peer.id)}
              onPointerDown={(event) => onPointerDown(event, peer.id)}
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
                  isPendingPeer(peer)
                    ? "pending"
                    : !peer.connected_online && !peer.discovery_online
                      ? "offline"
                      : ""
                }`}
              >
                {isPendingPeer(peer)
                  ? "待授权"
                  : peer.connected_online
                    ? "在线"
                    : peer.discovery_online
                      ? "可连接"
                      : "离线"}
              </div>
            </div>
          );
        })}

        {windowSessions.map((session) => (
          <div
            className={`window-surface ${draggingWindowId === session.session_id ? "dragging" : ""}`}
            key={`${session.session_id}-${session.deviceId}`}
            onPointerDown={(event) =>
              onWindowPointerDown(
                event,
                session.session_id,
                session.renderX,
                session.renderY,
                session.x,
                session.y
              )
            }
            style={{
              left: session.renderX,
              top: session.renderY,
              width: session.renderWidth,
              height: session.renderHeight,
              zIndex: draggingWindowId === session.session_id ? 8 : 6,
            }}
          >
            {windowPreviews[session.session_id] ? (
              <img
                className="window-surface-preview"
                src={windowPreviews[session.session_id].data_url}
                alt={session.title}
                draggable={false}
                style={{
                  width: session.fullRenderWidth,
                  height: session.fullRenderHeight,
                  transform: `translate(${-session.cropX * (session.fullRenderWidth / session.width)}px, ${-session.cropY * (session.fullRenderHeight / session.height)}px)`,
                }}
              />
            ) : null}
            <div className="window-surface-bar">
              <span className="window-surface-app">{session.app_name}</span>
              <span className="window-surface-size">
                {session.cropWidth} x {session.cropHeight}
              </span>
            </div>
            <div className="window-surface-title">{session.title}</div>
          </div>
        ))}

        <div className="hint">{hintText}</div>
      </div>
    </main>
  );
}
