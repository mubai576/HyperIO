import type { PointerEvent as ReactPointerEvent, Ref } from "react";
import {
  LOCAL_DEVICE_ID,
  LOCAL_DEVICE_NAME,
} from "../../hooks/useControllerLayout";
import type { PeerInfo } from "../../types";
import { isPendingPeer, screenLabel } from "../../utils";
import type { ScreenPosition, ScreenSize } from "./types";

type ControllerLayoutCanvasProps = {
  peers: PeerInfo[];
  sizes: Record<string, ScreenSize>;
  renderPositions: Record<string, ScreenPosition>;
  selectedId: string;
  draggingId: string | null;
  hintText: string;
  selectedName: string;
  selectedAnchorName: string;
  selectedSide: string;
  sharedEdge: string;
  canvasRef: Ref<HTMLDivElement>;
  onSelect: (deviceId: string) => void;
  onPointerDown: (
    event: ReactPointerEvent<HTMLDivElement>,
    deviceId: string
  ) => void;
};

const LOCAL_SCREEN_SIZE: ScreenSize = { width: 240, height: 136 };

export function ControllerLayoutCanvas(props: ControllerLayoutCanvasProps) {
  const {
    peers,
    sizes,
    renderPositions,
    selectedId,
    draggingId,
    hintText,
    selectedName,
    selectedAnchorName,
    selectedSide,
    sharedEdge,
    canvasRef,
    onSelect,
    onPointerDown,
  } = props;

  return (
    <main className="panel canvas">
      <div className="panel-title">屏幕布局</div>
      <div className="panel-sub">
        所有布局坐标都基于虚拟屏幕，画布只负责居中显示，不会直接改动实际屏幕坐标。
      </div>

      <div className="canvas-toolbar">
        <div className="legend">
          <span className="legend-dot primary" />
          主显示器
        </div>
        <div className="legend">
          <span className="legend-dot crossing" />
          吸附连接
        </div>
        <div className="canvas-copy">
          初始布局会居中铺开，拖拽过程中会自动贴边吸附。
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
            共享边长 <strong>{sharedEdge}</strong>
          </span>
        </div>
      </div>

      <div className="canvas-area cross-enabled edge-enabled" ref={canvasRef}>
        <div className="grid-bg" />
        <div className="origin-tag">主显示器基准</div>

        <div
          className={`screen ${selectedId === LOCAL_DEVICE_ID ? "is-selected" : ""}`}
          data-device={LOCAL_DEVICE_ID}
          onClick={() => onSelect(LOCAL_DEVICE_ID)}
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

        <div className="hint">{hintText}</div>
      </div>
    </main>
  );
}
