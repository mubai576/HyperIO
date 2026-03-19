import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ControlledPage } from "./components/ControlledPage";
import { ControllerPage } from "./components/ControllerPage";
import { PermissionGuide } from "./components/PermissionGuide";
import { SettingsPage } from "./components/SettingsPage";
import { TopBar } from "./components/TopBar";
import type { AppMode, AppRole, PeerFilter, PeerInfo, PermissionStatus, RecentPeer } from "./types";
import { isPendingPeer, loadBool, loadMode, loadRole, statusLabel, STORAGE } from "./utils";

export default function App() {
  const [role, setRole] = useState<AppRole>(() => loadRole());
  const [mode, setMode] = useState<AppMode>(() => loadMode());
  const [rememberPairCode, setRememberPairCode] = useState(true);
  const [code, setCode] = useState("");
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [lastSync, setLastSync] = useState("-");
  const [recents, setRecents] = useState<RecentPeer[]>([]);
  const [filter, setFilter] = useState<PeerFilter>("all");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [permission, setPermission] = useState<PermissionStatus | null>(null);
  const [permissionLoading, setPermissionLoading] = useState(false);
  const [showPermissionGuide, setShowPermissionGuide] = useState(false);
  const [suppressPermissionGuide, setSuppressPermissionGuide] = useState(false);
  const [mouseRateHz, setMouseRateHz] = useState(125);
  const [runAsAdmin, setRunAsAdmin] = useState(false);
  const [launchOnBoot, setLaunchOnBoot] = useState(false);
  const [silentStart, setSilentStart] = useState(false);

  const totalOnline = useMemo(() => peers.filter((peer) => peer.connected_online).length, [peers]);
  const pendingPeers = useMemo(
    () => peers.filter((peer) => isPendingPeer(peer) && peer.connected_online),
    [peers]
  );
  const discoveredPeers = useMemo(
    () => peers.filter((peer) => peer.state === "discovered" && peer.discovery_online),
    [peers]
  );
  const filteredPeers = useMemo(() => {
    if (filter === "online") return peers.filter((peer) => peer.connected_online);
    if (filter === "pending") return peers.filter((peer) => isPendingPeer(peer));
    return peers;
  }, [filter, peers]);
  const mismatchPeers = useMemo(
    () => peers.filter((peer) => peer.last_error === "fingerprint mismatch"),
    [peers]
  );
  const controlledHistory = useMemo(() => recents.slice(0, 6), [recents]);

  const loadPermissionStatus = async () => {
    setPermissionLoading(true);
    try {
      const status = await invoke<PermissionStatus>("check_permissions");
      setPermission(status);
    } catch {
      // ignore
    } finally {
      setPermissionLoading(false);
    }
  };

  const relaunchAsAdmin = async () => {
    try {
      await invoke("relaunch_as_admin");
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    try {
      const remember = localStorage.getItem(STORAGE.rememberPairCode);
      if (remember === "0") setRememberPairCode(false);
      const savedCode = localStorage.getItem(STORAGE.pairCode);
      if (savedCode && remember !== "0") setCode(savedCode);
      const savedRecents = localStorage.getItem(STORAGE.recents);
      if (savedRecents) setRecents(JSON.parse(savedRecents) as RecentPeer[]);
      const savedFilter = localStorage.getItem(STORAGE.filter);
      if (savedFilter === "all" || savedFilter === "online" || savedFilter === "pending") setFilter(savedFilter);
      const savedCollapsed = localStorage.getItem(STORAGE.collapsed);
      if (savedCollapsed) setCollapsed(JSON.parse(savedCollapsed) as Record<string, boolean>);
      setSuppressPermissionGuide(loadBool(STORAGE.permissionSuppress, false));
      setRunAsAdmin(loadBool(STORAGE.runAsAdmin, false));
      setLaunchOnBoot(loadBool(STORAGE.launchOnBoot, false));
      setSilentStart(loadBool(STORAGE.silentStart, false));
      const savedRate = Number(localStorage.getItem(STORAGE.mouseRateHz));
      if (!Number.isNaN(savedRate)) setMouseRateHz(Math.min(1000, Math.max(125, Math.round(savedRate))));
    } catch {
      // ignore
    }

    const tick = async () => {
      try {
        const list = await invoke<PeerInfo[]>("list_peers");
        setPeers(list);
        setLastSync(new Date().toLocaleTimeString());
        localStorage.setItem(STORAGE.peersCache, JSON.stringify(list));
      } catch {
        if (peers.length !== 0) return;
        try {
          const cached = localStorage.getItem(STORAGE.peersCache);
          if (cached) {
            setPeers(JSON.parse(cached) as PeerInfo[]);
            setLastSync("缓存");
          }
        } catch {
          // ignore
        }
      }
    };

    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    const acked = loadBool(STORAGE.permissionAck, false);
    if (!acked && !suppressPermissionGuide) setShowPermissionGuide(true);
    loadPermissionStatus();
  }, [suppressPermissionGuide]);

  useEffect(() => {
    if (mode === "controller" || mode === "controlled") setRole(mode);
    try {
      localStorage.setItem(STORAGE.mode, mode);
    } catch {
      // ignore
    }
  }, [mode]);

  useEffect(() => {
    invoke("set_role", { role }).catch(() => {
      // ignore
    });
    try {
      localStorage.setItem(STORAGE.role, role);
    } catch {
      // ignore
    }
  }, [role]);

  useEffect(() => {
    invoke("set_mouse_report_rate", { hz: mouseRateHz }).catch(() => {
      // ignore
    });
    try {
      localStorage.setItem(STORAGE.mouseRateHz, String(mouseRateHz));
    } catch {
      // ignore
    }
  }, [mouseRateHz]);

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) return;
    await invoke("set_pair_code", { code: trimmed });
    try {
      if (rememberPairCode) localStorage.setItem(STORAGE.pairCode, trimmed);
      else localStorage.removeItem(STORAGE.pairCode);
    } catch {
      // ignore
    }
  };

  const recordRecent = (peerId: string) => {
    const peer = peers.find((item) => item.id === peerId);
    if (!peer) return;
    const next = [
      { id: peer.id, name: peer.name, addr: peer.addr, lastSeen: Date.now() },
      ...recents.filter((item) => item.id !== peer.id),
    ].slice(0, 8);
    setRecents(next);
    try {
      localStorage.setItem(STORAGE.recents, JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const connectPeer = async (peerId: string) => {
    await invoke("connect_peer", { peerId });
    recordRecent(peerId);
  };

  const disconnectPeer = async (peerId: string) => {
    await invoke("disconnect_peer", { peerId });
  };

  const allowPeer = async (peerId: string) => {
    await invoke("allow_peer", { peerId });
    recordRecent(peerId);
  };

  const denyPeer = async (peerId: string) => {
    await invoke("deny_peer", { peerId });
  };

  const removePeer = async (peerId: string) => {
    await invoke("remove_peer", { peerId });
    const nextRecents = recents.filter((peer) => peer.id !== peerId);
    const nextCollapsed = { ...collapsed };
    delete nextCollapsed[peerId];
    setRecents(nextRecents);
    setCollapsed(nextCollapsed);
    try {
      localStorage.setItem(STORAGE.recents, JSON.stringify(nextRecents));
      localStorage.setItem(STORAGE.collapsed, JSON.stringify(nextCollapsed));
    } catch {
      // ignore
    }
  };

  const clearTrust = async (peerId: string) => {
    await invoke("clear_trust", { peerId });
    const peer = peers.find((item) => item.id === peerId);
    if (role === "controller" && peer?.discovery_online) await connectPeer(peerId);
  };

  const clearRecents = () => {
    setRecents([]);
    try {
      localStorage.removeItem(STORAGE.recents);
    } catch {
      // ignore
    }
  };

  const toggleRememberPairCode = () => {
    const next = !rememberPairCode;
    setRememberPairCode(next);
    try {
      localStorage.setItem(STORAGE.rememberPairCode, next ? "1" : "0");
      if (!next) localStorage.removeItem(STORAGE.pairCode);
    } catch {
      // ignore
    }
  };

  const setPeerFilter = (next: PeerFilter) => {
    setFilter(next);
    try {
      localStorage.setItem(STORAGE.filter, next);
    } catch {
      // ignore
    }
  };

  const toggleCollapsed = (peerId: string) => {
    const next = { ...collapsed, [peerId]: !collapsed[peerId] };
    setCollapsed(next);
    try {
      localStorage.setItem(STORAGE.collapsed, JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const closePermissionGuide = () => {
    setShowPermissionGuide(false);
    try {
      localStorage.setItem(STORAGE.permissionAck, "1");
      localStorage.setItem(STORAGE.permissionSuppress, suppressPermissionGuide ? "1" : "0");
    } catch {
      // ignore
    }
  };

  const updateBoolSetting = (key: string, value: boolean, setter: (next: boolean) => void) => {
    setter(value);
    try {
      localStorage.setItem(key, value ? "1" : "0");
    } catch {
      // ignore
    }
  };

  const toggleAdminMode = async (next: boolean) => {
    updateBoolSetting(STORAGE.runAsAdmin, next, setRunAsAdmin);
    if (next && !permission?.is_admin) await relaunchAsAdmin();
  };

  const rightActions =
    mode === "controller" ? (
      <div className="top-actions-group">
        <button className="btn-secondary" onClick={clearRecents}>
          清空记录
        </button>
        <button className="btn-primary" onClick={submitCode}>
          应用配对码
        </button>
      </div>
    ) : mode === "controlled" ? (
      <div className="top-actions-group">
        <button className="btn-secondary" onClick={loadPermissionStatus} disabled={permissionLoading}>
          {permissionLoading ? "检测中..." : "刷新状态"}
        </button>
      </div>
    ) : (
      <div className="top-actions-group">
        <button className="btn-secondary">查看日志</button>
      </div>
    );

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
          code={code}
          setCode={setCode}
          rememberPairCode={rememberPairCode}
          toggleRememberPairCode={toggleRememberPairCode}
          submitCode={submitCode}
          pendingPeers={pendingPeers}
          discoveredPeers={discoveredPeers}
          mismatchPeers={mismatchPeers}
          clearTrust={clearTrust}
          recents={recents}
          peers={peers}
          clearRecents={clearRecents}
          connectPeer={connectPeer}
          lastSync={lastSync}
          filter={filter}
          setPeerFilter={setPeerFilter}
          filteredPeers={filteredPeers}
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
          permissionLoading={permissionLoading}
          loadPermissionStatus={loadPermissionStatus}
          runAsAdmin={runAsAdmin}
          toggleAdminMode={toggleAdminMode}
          launchOnBoot={launchOnBoot}
          setLaunchOnBoot={(next) => updateBoolSetting(STORAGE.launchOnBoot, next, setLaunchOnBoot)}
          silentStart={silentStart}
          setSilentStart={(next) => updateBoolSetting(STORAGE.silentStart, next, setSilentStart)}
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
