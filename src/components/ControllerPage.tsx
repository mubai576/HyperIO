import { ControllerDevicePanel } from "./controller/ControllerDevicePanel";
import { ControllerLayoutCanvas } from "./controller/ControllerLayoutCanvas";
import type { ControllerPageProps } from "./controller/types";
import { useControllerLayout } from "../hooks/useControllerLayout";
import { useWindowStreams } from "../hooks/useWindowStreams";

export function ControllerPage(props: ControllerPageProps) {
  const streams = useWindowStreams(props.peers);
  const layout = useControllerLayout(
    props.filteredPeers,
    streams.sessions,
    streams.moveWindowStreamSurface
  );

  return (
    <main className="layout mode-panel active">
      <ControllerDevicePanel
        pendingPeers={props.pendingPeers}
        discoveredPeers={props.discoveredPeers}
        mismatchPeers={props.mismatchPeers}
        clearTrust={props.clearTrust}
        peers={props.peers}
        connectPeer={props.connectPeer}
        filteredPeers={props.filteredPeers}
        collapsed={props.collapsed}
        toggleCollapsed={props.toggleCollapsed}
        disconnectPeer={props.disconnectPeer}
        removePeer={props.removePeer}
        localDisplay={layout.localDisplay}
        selectedId={layout.selectedId}
        onSelect={layout.handleScreenClick}
        streamableWindows={streams.windows}
        streamSessions={streams.sessions}
        streamPreviews={streams.frameResources}
        streamEvents={streams.eventsBySession}
        streamLoading={streams.loading}
        openWindowStream={async (window) => {
          await streams.openWindowStream(window);
        }}
        closeWindowStream={async (sessionId) => {
          await streams.closeWindowStream(sessionId);
        }}
      />

      <ControllerLayoutCanvas
        peers={props.filteredPeers}
        localDisplay={layout.localDisplay}
        sizes={layout.sizes}
        renderPositions={layout.renderPositions}
        selectedId={layout.selectedId}
        draggingId={layout.draggingId}
        hintText={layout.hintText}
        selectedName={layout.selectedPeer?.name ?? layout.localDisplay.name}
        selectedAnchorName={layout.selectedAnchorName}
        selectedSide={layout.selectedSide}
        sharedEdge={layout.sharedEdge}
        windowSessions={layout.renderWindowSessions}
        windowPreviews={streams.frameResources}
        draggingWindowId={layout.draggingWindowId}
        canvasRef={layout.canvasRef}
        onSelect={layout.handleScreenClick}
        onResetLayout={layout.resetLayout}
        onPointerDown={layout.startDragging}
        onWindowPointerDown={layout.startWindowDragging}
      />
    </main>
  );
}
