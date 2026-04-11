import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ControlledPage } from "./components/ControlledPage";
import { ControllerPage } from "./components/ControllerPage";
import { CursorOverlay } from "./components/CursorOverlay";
import { LogViewerModal } from "./components/LogViewerModal";
import { PermissionGuide } from "./components/PermissionGuide";
import { RemoteOverlayWindow } from "./components/RemoteOverlayWindow";
import { SettingsPage } from "./components/SettingsPage";
import { TopBar } from "./components/TopBar";
import { useToast } from "./components/ToastProvider";
import { useAppShell } from "./hooks/useAppShell";
import { usePeerState } from "./hooks/usePeerState";
import { useRemoteWindowStreams } from "./hooks/useRemoteWindowStreams";
import { useSettingsState } from "./hooks/useSettingsState";
import { useWindowStreamingState } from "./hooks/useWindowStreamingState";
import { statusLabel } from "./utils";

const LOG_LIMIT = 300;
const LOG_REFRESH_MS = 2000;

const reverseLogLines = (content: string) => {
  const lines = content.split("\n").filter((line) => line.length > 0);
  return lines.reverse().join("\n");
};

export default function App() {
  if (getCurrentWindow().label === "remote_overlay") {
    return <RemoteOverlayWindow />;
  }

  return <MainApp />;
}

function MainApp() {
  const { showToast } = useToast();
  const { mode, setMode, role } = useAppShell();
  const {
    inputMode,
    setInputMode,
    captureProvider,
    setCaptureProvider,
    captureCapabilities,
    captureProviderError,
    virtualCursor,
  } = useWindowStreamingState();
  const remoteWindowStreams = useRemoteWindowStreams();
  const {
    peers,
    collapsed,
    totalOnline,
    pendingPeers,
    discoveredPeers,
    mismatchPeers,
    connectedPeers,
    controlledHistory,
    connectPeer,
    disconnectPeer,
    allowPeer,
    denyPeer,
    removePeer,
    removeRecent,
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
    settingsBusy,
    submitCode,
    toggleAdminMode,
    setLaunchOnBoot,
    setSilentStart,
    closePermissionGuide,
    relaunchAsAdmin,
  } = useSettingsState(role);

  const [showLogViewer, setShowLogViewer] = useState(false);
  const [logContent, setLogContent] = useState("");
  const [logLoading, setLogLoading] = useState(false);
  const [autoRefreshLogs, setAutoRefreshLogs] = useState(true);
  const [logFilter, setLogFilter] = useState("");

  const clearTrust = async (peerId: string) => {
    await invoke("clear_trust", { peerId });
    const peer = peers.find((item) => item.id === peerId);
    if (role === "controller" && peer?.discovery_online) {
      await connectPeer(peerId);
    }
  };

  const openLogFile = async () => {
    try {
      await invoke("open_logs");
    } catch {
      showToast({ tone: "error", message: "日志文件打开失败。" });
    }
  };

  const refreshLogs = async () => {
    setLogLoading(true);
    try {
      const content = await invoke<string>("get_console_logs", {
        limit: LOG_LIMIT,
      });
      setLogContent(reverseLogLines(content));
    } catch {
      setLogContent("日志读取失败。");
    } finally {
      setLogLoading(false);
    }
  };

  const clearLogs = async () => {
    setLogLoading(true);
    try {
      await invoke("clear_console_logs");
      setLogContent("");
      showToast({ tone: "success", message: "日志已清空。" });
    } catch {
      setLogContent("日志清空失败。");
      showToast({ tone: "error", message: "日志清空失败。" });
    } finally {
      setLogLoading(false);
    }
  };

  const openLogViewer = async () => {
    setShowLogViewer(true);
    await refreshLogs();
  };

  const filteredLogContent = useMemo(() => {
    const keyword = logFilter.trim().toLowerCase();
    if (!keyword) {
      return logContent;
    }
    return logContent
      .split("\n")
      .filter((line) => line.toLowerCase().includes(keyword))
      .join("\n");
  }, [logContent, logFilter]);

  const copyLogs = async () => {
    try {
      await navigator.clipboard.writeText(filteredLogContent || "");
      showToast({ tone: "success", message: "日志已复制到剪贴板。" });
    } catch {
      showToast({ tone: "error", message: "日志复制失败。" });
    }
  };

  useEffect(() => {
    if (!showLogViewer || !autoRefreshLogs) {
      return;
    }

    const id = window.setInterval(() => {
      void refreshLogs();
    }, LOG_REFRESH_MS);

    return () => window.clearInterval(id);
  }, [autoRefreshLogs, showLogViewer]);

  const rightActions =
    mode === "settings" ? (
      <div className="top-mode-actions active">
        <button
          className="btn ghost"
          type="button"
          onClick={() => void openLogViewer()}
        >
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

      {mode === "controller" ? (
        <ControllerPage
          pendingPeers={pendingPeers}
          discoveredPeers={discoveredPeers}
          mismatchPeers={mismatchPeers}
          clearTrust={clearTrust}
          peers={peers}
          connectPeer={connectPeer}
          filteredPeers={peers}
          collapsed={collapsed}
          toggleCollapsed={toggleCollapsed}
          disconnectPeer={disconnectPeer}
          removePeer={removePeer}
        />
      ) : null}

      {mode === "controlled" ? (
        <ControlledPage
          pendingPeers={pendingPeers}
          connectedPeers={connectedPeers}
          controlledHistory={controlledHistory}
          remoteWindowStreams={remoteWindowStreams}
          allowPeer={allowPeer}
          denyPeer={denyPeer}
          disconnectPeer={disconnectPeer}
          removeRecent={removeRecent}
        />
      ) : null}

      {mode === "settings" ? (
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
          inputMode={inputMode}
          setInputMode={setInputMode}
          captureProvider={captureProvider}
          setCaptureProvider={setCaptureProvider}
          captureCapabilities={captureCapabilities}
          captureProviderError={captureProviderError}
          settingsBusy={settingsBusy}
        />
      ) : null}

      {showPermissionGuide ? (
        <PermissionGuide
          permission={permission}
          suppressPermissionGuide={suppressPermissionGuide}
          setSuppressPermissionGuide={setSuppressPermissionGuide}
          closePermissionGuide={closePermissionGuide}
          relaunchAsAdmin={relaunchAsAdmin}
        />
      ) : null}

      {showLogViewer ? (
        <LogViewerModal
          content={filteredLogContent}
          loading={logLoading}
          autoRefresh={autoRefreshLogs}
          filterText={logFilter}
          onFilterChange={setLogFilter}
          onToggleAutoRefresh={setAutoRefreshLogs}
          onRefresh={() => void refreshLogs()}
          onClear={() => void clearLogs()}
          onCopy={() => void copyLogs()}
          onOpenFile={() => void openLogFile()}
          onClose={() => setShowLogViewer(false)}
        />
      ) : null}

      <CursorOverlay
        cursor={virtualCursor}
        enabled={inputMode === "window_streaming"}
      />
    </div>
  );
}
