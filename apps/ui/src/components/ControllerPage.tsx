import { ControllerDevicePanel } from "./controller/ControllerDevicePanel";
import { ControllerLayoutCanvas } from "./controller/ControllerLayoutCanvas";
import type { ControllerPageProps } from "./controller/types";
import {
  LOCAL_DEVICE_NAME,
  useControllerLayout,
} from "../hooks/useControllerLayout";

export function ControllerPage(props: ControllerPageProps) {
  const layout = useControllerLayout(props.filteredPeers);

  return (
    <main className="layout mode-panel active">
      <ControllerDevicePanel
        pendingPeers={props.pendingPeers}
        discoveredPeers={props.discoveredPeers}
        mismatchPeers={props.mismatchPeers}
        clearTrust={props.clearTrust}
        recents={props.recents}
        peers={props.peers}
        clearRecents={props.clearRecents}
        connectPeer={props.connectPeer}
        filteredPeers={props.filteredPeers}
        collapsed={props.collapsed}
        toggleCollapsed={props.toggleCollapsed}
        disconnectPeer={props.disconnectPeer}
        removePeer={props.removePeer}
        selectedId={layout.selectedId}
        onSelect={layout.handleScreenClick}
        resetLayout={layout.resetLayout}
      />

      <ControllerLayoutCanvas
        peers={props.filteredPeers}
        sizes={layout.sizes}
        renderPositions={layout.renderPositions}
        selectedId={layout.selectedId}
        draggingId={layout.draggingId}
        hintText={layout.hintText}
        selectedName={layout.selectedPeer?.name ?? LOCAL_DEVICE_NAME}
        selectedAnchorName={layout.selectedAnchorName}
        selectedSide={layout.selectedSide}
        sharedEdge={layout.sharedEdge}
        canvasRef={layout.canvasRef}
        onSelect={layout.handleScreenClick}
        onPointerDown={layout.startDragging}
      />
    </main>
  );
}
