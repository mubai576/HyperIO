import { invoke } from "@tauri-apps/api/core";
import { ControlledPage } from "./components/ControlledPage";
import { ControllerPage } from "./components/ControllerPage";
import { PermissionGuide } from "./components/PermissionGuide";
import { SettingsPage } from "./components/SettingsPage";
import { TopBar } from "./components/TopBar";
import { useAppShell } from "./hooks/useAppShell";
import { usePeerState } from "./hooks/usePeerState";
import { useSettingsState } from "./hooks/useSettingsState";
import { statusLabel } from "./utils";

export default function App() {
  const { mode, setMode, role } = useAppShell();
  const {
    peers,
    recents,
    collapsed,
    totalOnline,
    pendingPeers,
    discoveredPeers,
    mismatchPeers,
    controlledHistory,
    connectPeer,
    disconnectPeer,
    allowPeer,
    denyPeer,
    removePeer,
    clearRecents,
    toggleCollapsed,
  } = usePeerState();
  const {
    code,
    setCode,
    permission,
    showPermissionGuide,
    suppressPermissionGuide,
    setSuppressPermissionGuide,
    mouseRateHz,
    setMouseRateHz,
    runAsAdmin,
    launchOnBoot,
    silentStart,
    submitCode,
    toggleAdminMode,
    setLaunchOnBoot,
    setSilentStart,
    closePermissionGuide,
    relaunchAsAdmin,
  } = useSettingsState(role);

  const clearTrust = async (peerId: string) => {
    await invoke("clear_trust", { peerId });
    const peer = peers.find((item) => item.id === peerId);
    if (role === "controller" && peer?.discovery_online) {
      await connectPeer(peerId);
    }
  };

  const openLogs = async () => {
    try {
      await invoke("open_logs");
    } catch {
      // ignore
    }
  };

  const rightActions =
    mode === "settings" ? (
      <div className="top-mode-actions active">
        <button className="btn ghost" type="button" onClick={() => void openLogs()}>
          查看日志
        </button>
      </div>
    ) : null;

  return (
    <div className="shell">
      <TopBar
        mode={mode}
        statusText={statusLabel(mode, totalOnline, pendingPeers.length)}
        onModeChange={setMode}
        rightActions={rightActions}
      />

      {mode === "controller" && (
        <ControllerPage
          pendingPeers={pendingPeers}
          discoveredPeers={discoveredPeers}
          mismatchPeers={mismatchPeers}
          clearTrust={clearTrust}
          recents={recents}
          peers={peers}
          clearRecents={clearRecents}
          connectPeer={connectPeer}
          filteredPeers={peers}
          collapsed={collapsed}
          toggleCollapsed={toggleCollapsed}
          disconnectPeer={disconnectPeer}
          removePeer={removePeer}
        />
      )}

      {mode === "controlled" && (
        <ControlledPage
          pendingPeers={pendingPeers}
          controlledHistory={controlledHistory}
          allowPeer={allowPeer}
          denyPeer={denyPeer}
        />
      )}

      {mode === "settings" && (
        <SettingsPage
          permission={permission}
          code={code}
          setCode={setCode}
          submitCode={submitCode}
          runAsAdmin={runAsAdmin}
          toggleAdminMode={toggleAdminMode}
          launchOnBoot={launchOnBoot}
          setLaunchOnBoot={setLaunchOnBoot}
          silentStart={silentStart}
          setSilentStart={setSilentStart}
          mouseRateHz={mouseRateHz}
          setMouseRateHz={setMouseRateHz}
        />
      )}

      {showPermissionGuide && (
        <PermissionGuide
          permission={permission}
          suppressPermissionGuide={suppressPermissionGuide}
          setSuppressPermissionGuide={setSuppressPermissionGuide}
          closePermissionGuide={closePermissionGuide}
          relaunchAsAdmin={relaunchAsAdmin}
        />
      )}
    </div>
  );
}
