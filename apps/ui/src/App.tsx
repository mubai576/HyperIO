import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type PeerInfo = {
  id: string;
  name: string;
  addr: string;
  state: string;
  caps: number;
  connected_online: boolean;
  discovery_online: boolean;
  last_error?: string | null;
  pending_since_ms?: number | null;
  retry_count?: number | null;
  retry_enabled?: boolean | null;
  user_initiated?: boolean | null;
  screen_w?: number | null;
  screen_h?: number | null;
};

type PermissionStatus = {
  platform: string;
  is_admin: boolean;
  clipboard_ok: boolean;
  clipboard_error?: string | null;
};

type AppRole = "controller" | "controlled";
type PeerFilter = "all" | "online" | "pending";
type AppPage = "dashboard" | "settings";

type RecentPeer = {
  id: string;
  name: string;
  addr: string;
  lastSeen: number;
};

const STORAGE = {
  role: "hyperio.role",
  pairCode: "hyperio.pair_code",
  rememberPairCode: "hyperio.remember_pair_code",
  peersCache: "hyperio.peers_cache",
  recents: "hyperio.recents",
  filter: "hyperio.peer_filter",
  collapsed: "hyperio.peer_collapsed",
  permissionAck: "hyperio.permission_ack",
  permissionSuppress: "hyperio.permission_suppress",
  allowControl: "hyperio.allow_control",
  allowControlled: "hyperio.allow_controlled",
  allowClipboard: "hyperio.allow_clipboard",
  allowStream: "hyperio.allow_stream",
  page: "hyperio.page",
  mouseRateHz: "hyperio.mouse_rate_hz",
};

const loadRole = (): AppRole => {
  try {
    const saved = localStorage.getItem(STORAGE.role);
    if (saved === "controller" || saved === "controlled") {
      return saved;
    }
  } catch {
    // ignore
  }
  return "controlled";
};

const loadPage = (): AppPage => {
  try {
    const saved = localStorage.getItem(STORAGE.page);
    if (saved === "dashboard" || saved === "settings") {
      return saved;
    }
  } catch {
    // ignore
  }
  return "dashboard";
};

const loadBool = (key: string, defaultValue: boolean) => {
  try {
    const value = localStorage.getItem(key);
    if (value === "0") return false;
    if (value === "1") return true;
  } catch {
    // ignore
  }
  return defaultValue;
};

export default function App() {
  const [role, setRole] = useState<AppRole>(() => loadRole());
  const [page, setPage] = useState<AppPage>(() => loadPage());
  const [rememberPairCode, setRememberPairCode] = useState(true);
  const [code, setCode] = useState("");
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [lastSync, setLastSync] = useState<string>("-");
  const [recents, setRecents] = useState<RecentPeer[]>([]);
  const [filter, setFilter] = useState<PeerFilter>("all");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [permission, setPermission] = useState<PermissionStatus | null>(null);
  const [permissionLoading, setPermissionLoading] = useState(false);
  const [showPermissionGuide, setShowPermissionGuide] = useState(false);
  const [suppressPermissionGuide, setSuppressPermissionGuide] = useState(false);
  const [allowControl, setAllowControl] = useState(true);
  const [allowControlled, setAllowControlled] = useState(true);
  const [allowClipboard, setAllowClipboard] = useState(true);
  const [allowStream, setAllowStream] = useState(false);
  const [mouseRateHz, setMouseRateHz] = useState(125);

  const totalOnline = useMemo(
    () => peers.filter((p) => p.connected_online).length,
    [peers]
  );

  const hasPending = useMemo(
    () => peers.some((p) => p.state === "pending" && p.connected_online),
    [peers]
  );

  const discoveredPeers = useMemo(
    () => peers.filter((p) => p.state === "discovered" && p.discovery_online),
    [peers]
  );

  const isPendingPeer = (peer: PeerInfo) =>
    peer.state === "pending" || peer.pending_since_ms != null;

  const filteredPeers = useMemo(() => {
    switch (filter) {
      case "online":
        return peers.filter((p) => p.connected_online);
      case "pending":
        return peers.filter((p) => isPendingPeer(p));
      default:
        return peers;
    }
  }, [filter, peers]);

  const mismatchPeers = useMemo(
    () => peers.filter((p) => p.last_error === "fingerprint mismatch"),
    [peers]
  );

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
      if (remember === "0") {
        setRememberPairCode(false);
      }
      const savedCode = localStorage.getItem(STORAGE.pairCode);
      if (savedCode && remember !== "0") {
        setCode(savedCode);
      }
      const savedRecents = localStorage.getItem(STORAGE.recents);
      if (savedRecents) {
        const parsed = JSON.parse(savedRecents) as RecentPeer[];
        setRecents(parsed);
      }
      const savedFilter = localStorage.getItem(STORAGE.filter);
      if (savedFilter === "all" || savedFilter === "online" || savedFilter === "pending") {
        setFilter(savedFilter);
      }
      const savedCollapsed = localStorage.getItem(STORAGE.collapsed);
      if (savedCollapsed) {
        const parsed = JSON.parse(savedCollapsed) as Record<string, boolean>;
        setCollapsed(parsed);
      }
      setSuppressPermissionGuide(loadBool(STORAGE.permissionSuppress, false));
      setAllowControl(loadBool(STORAGE.allowControl, true));
      setAllowControlled(loadBool(STORAGE.allowControlled, true));
      setAllowClipboard(loadBool(STORAGE.allowClipboard, true));
      setAllowStream(loadBool(STORAGE.allowStream, false));
      const savedRate = Number(localStorage.getItem(STORAGE.mouseRateHz));
      if (!Number.isNaN(savedRate)) {
        const clamped = Math.min(1000, Math.max(125, Math.round(savedRate)));
        setMouseRateHz(clamped);
      }
    } catch {
      // ignore
    }

    const tick = async () => {
      try {
        const list = await invoke<PeerInfo[]>("list_peers");
        setPeers(list);
        setLastSync(new Date().toLocaleTimeString());
        try {
          localStorage.setItem(STORAGE.peersCache, JSON.stringify(list));
        } catch {
          // ignore
        }
      } catch {
        if (peers.length === 0) {
          try {
            const cached = localStorage.getItem(STORAGE.peersCache);
            if (cached) {
              const parsed = JSON.parse(cached) as PeerInfo[];
              setPeers(parsed);
              setLastSync("缓存");
            }
          } catch {
            // ignore
          }
        }
      }
    };
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const acked = loadBool(STORAGE.permissionAck, false);
    if (!acked && !suppressPermissionGuide) {
      setShowPermissionGuide(true);
    }
    loadPermissionStatus();
  }, [suppressPermissionGuide]);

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

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE.page, page);
    } catch {
      // ignore
    }
  }, [page]);

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) return;
    await invoke("set_pair_code", { code: trimmed });
    try {
      if (rememberPairCode) {
        localStorage.setItem(STORAGE.pairCode, trimmed);
      } else {
        localStorage.removeItem(STORAGE.pairCode);
      }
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
    const next = recents.filter((r) => r.id !== peerId);
    if (next.length !== recents.length) {
      setRecents(next);
      try {
        localStorage.setItem(STORAGE.recents, JSON.stringify(next));
      } catch {
        // ignore
      }
    }
    if (collapsed[peerId]) {
      const nextCollapsed = { ...collapsed };
      delete nextCollapsed[peerId];
      setCollapsed(nextCollapsed);
      try {
        localStorage.setItem(STORAGE.collapsed, JSON.stringify(nextCollapsed));
      } catch {
        // ignore
      }
    }
  };

  const clearTrust = async (peerId: string) => {
    await invoke("clear_trust", { peerId });
    const peer = peers.find((p) => p.id === peerId);
    if (role === "controller" && peer && peer.discovery_online) {
      await connectPeer(peerId);
    }
  };

  const recordRecent = (peerId: string) => {
    const peer = peers.find((p) => p.id === peerId);
    if (!peer) return;
    const next = [
      { id: peer.id, name: peer.name, addr: peer.addr, lastSeen: Date.now() },
      ...recents.filter((r) => r.id !== peer.id),
    ].slice(0, 8);
    setRecents(next);
    try {
      localStorage.setItem(STORAGE.recents, JSON.stringify(next));
    } catch {
      // ignore
    }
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
      if (!next) {
        localStorage.removeItem(STORAGE.pairCode);
      }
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

  const pendingLabel = (peer: PeerInfo) => {
    if (!peer.retry_enabled) {
      return "等待授权";
    }
    const retry = peer.retry_count ?? 0;
    const attempt = Math.min(retry + 1, 5);
    return `等待授权 ${attempt}/5`;
  };

  const screenLabel = (peer: PeerInfo) => {
    if (!peer.screen_w || !peer.screen_h) return "未知";
    return `${peer.screen_w}x${peer.screen_h}`;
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

  const updateToggle = (
    key: string,
    value: boolean,
    setter: (next: boolean) => void
  ) => {
    setter(value);
    try {
      localStorage.setItem(key, value ? "1" : "0");
    } catch {
      // ignore
    }
  };

  return (
    <div className="app">
      <header className="header">
        <div className="brand">
          <h1>HyperIO</h1>
          <span>连接控制台 · 发现与授权</span>
        </div>
        <div className="header-actions">
          <div className="nav-toggle">
            <button
              className={page === "dashboard" ? "is-active" : ""}
              onClick={() => setPage("dashboard")}
            >
              连接
            </button>
            <button
              className={page === "settings" ? "is-active" : ""}
              onClick={() => setPage("settings")}
            >
              设置
            </button>
          </div>
          {permission && (
            <div className={`perm-badge ${permission.is_admin ? "good" : "warn"}`}>
              {permission.is_admin ? "管理员模式" : "标准权限"}
            </div>
          )}
          <div className="role-toggle">
            <button
              className={role === "controller" ? "is-active" : ""}
              onClick={() => setRole("controller")}
            >
              控制端
            </button>
            <button
              className={role === "controlled" ? "is-active" : ""}
              onClick={() => setRole("controlled")}
            >
              被控端
            </button>
          </div>
          <div className="pulse">在线 {totalOnline} / {peers.length}</div>
        </div>
      </header>

      {page === "dashboard" ? (
        <main className="layout">
          <section className="panel">
            <h2>配对码</h2>
            <div className="code-input">
              <input
                type="text"
                placeholder="输入 6 位码"
                value={code}
                maxLength={6}
                onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
              />
              <button onClick={submitCode}>应用</button>
            </div>
            <label className="remember">
              <input
                type="checkbox"
                checked={rememberPairCode}
                onChange={toggleRememberPairCode}
              />
              记住配对码
            </label>
            <p className="small">
              配对码用于局域网发现过滤。只会广播哈希，不会广播明文。
            </p>
            <div className={`status ${hasPending ? "warn" : ""}`}>
              {role === "controller" ? (
                discoveredPeers.length > 0
                  ? `发现 ${discoveredPeers.length} 台设备，可发起连接。`
                  : "暂无可连接设备。"
              ) : hasPending ? (
                "有设备等待授权，请在右侧列表处理。"
              ) : (
                "暂无待授权设备。"
              )}
            </div>

            {mismatchPeers.length > 0 && (
              <div className="alert">
                <div className="alert-title">设备身份变化</div>
                <div className="small">
                  以下设备的证书指纹已变化，需要在当前设备重新授权。
                </div>
                {role === "controller" && (
                  <div className="small">
                    控制端无法替代被控端清信任，请在被控端点击下面按钮。
                  </div>
                )}
                <div className="alert-actions">
                  {mismatchPeers.map((p) => (
                    <button
                      key={p.id}
                      className="btn-approve"
                      onClick={() => clearTrust(p.id)}
                    >
                      重新授权 · {p.name}
                    </button>
                  ))}
                </div>
              </div>
            )}
            <div className="recent">
              <div className="recent-header">
                <span>最近设备</span>
                <button className="btn-ghost" onClick={clearRecents}>
                  清空
                </button>
              </div>
              {recents.length === 0 ? (
                <div className="small">暂无记录。</div>
              ) : (
                <div className="recent-list">
                  {recents.map((r) => {
                    const current = peers.find((p) => p.id === r.id);
                    const canConnect =
                      role === "controller" &&
                      current &&
                      current.state === "discovered" &&
                      current.discovery_online;
                    return (
                      <div className="recent-item" key={r.id}>
                        <div>
                          <div className="device-name">{r.name}</div>
                          <div className="device-id">ID: {r.id}</div>
                        </div>
                        <button
                          className="btn-ghost"
                          disabled={!canConnect}
                          onClick={() => connectPeer(r.id)}
                        >
                          {current?.discovery_online ? "连接" : "尝试连接"}
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </section>

          <section className="panel">
            <h2>设备列表</h2>
            <div className="small">最近刷新：{lastSync}</div>
            <div className="filters">
              <button
                className={filter === "all" ? "is-active" : ""}
                onClick={() => setPeerFilter("all")}
              >
                全部
              </button>
              <button
                className={filter === "online" ? "is-active" : ""}
                onClick={() => setPeerFilter("online")}
              >
                在线
              </button>
              <button
                className={filter === "pending" ? "is-active" : ""}
                onClick={() => setPeerFilter("pending")}
              >
                待授权
              </button>
            </div>
            <div className="devices">
              {filteredPeers.length === 0 ? (
                <div className="empty">暂无设备，确认两端网络与配对码一致。</div>
              ) : (
                filteredPeers.map((p) => (
                  <div className="device" key={p.id}>
                    <div className="device-header">
                      <div className="device-title">
                        <div className="device-name">{p.name}</div>
                        <div className="device-id">ID: {p.id}</div>
                      </div>
                      <div className="device-header-actions">
                        <div
                          className={`badge ${
                            isPendingPeer(p)
                              ? "waiting"
                              : p.last_error === "waiting_reconnect"
                              ? "waiting"
                              : p.connected_online
                              ? "online"
                              : p.discovery_online
                              ? "discovered"
                              : "offline"
                          }`}
                        >
                          {isPendingPeer(p)
                            ? "pending"
                            : p.last_error === "waiting_reconnect"
                            ? "waiting"
                            : p.connected_online
                            ? "online"
                            : p.discovery_online
                            ? "discovered"
                            : "offline"}
                        </div>
                        <button
                          className="btn-mini"
                          onClick={() => toggleCollapsed(p.id)}
                        >
                          {collapsed[p.id] ? "展开" : "收起"}
                        </button>
                      </div>
                    </div>
                    {!collapsed[p.id] && (
                      <>
                        <div className="meta">ADDR: {p.addr}</div>
                        <div className="meta">RES: {screenLabel(p)}</div>
                        <div className="meta">STATE: {p.state}</div>
                        <div className="meta">CAPS: 0x{p.caps.toString(16)}</div>
                        {p.last_error && (
                          <div className="meta error">
                            ERR:{" "}
                            {p.last_error === "fingerprint mismatch"
                              ? "设备身份变化，需要重新授权"
                              : p.last_error === "waiting_reconnect"
                              ? "等待对端重新连接"
                              : p.last_error === "no_common_caps"
                              ? "能力不匹配，无法建立连接"
                              : p.last_error === "timeout"
                              ? "等待超时，请重试"
                              : p.last_error}
                          </div>
                        )}
                      </>
                    )}
                    {role === "controller" && p.state === "discovered" && (
                      <div className="actions">
                        <button
                          className="btn-approve"
                          onClick={() => connectPeer(p.id)}
                          disabled={p.last_error === "no_common_caps"}
                        >
                          {p.discovery_online ? "连接" : "尝试连接"}
                        </button>
                        <button className="btn-ghost" disabled>
                          未发起
                        </button>
                      </div>
                    )}
                    {role === "controller" && p.connected_online && (
                      <div className="actions">
                        <button
                          className="btn-ghost"
                          onClick={() => disconnectPeer(p.id)}
                        >
                          断开
                        </button>
                      </div>
                    )}
                    {role === "controller" && p.state === "pending" && p.connected_online && (
                      <div className="actions">
                        <button className="btn-approve" disabled>
                          {pendingLabel(p)}
                        </button>
                        <button className="btn-ghost" disabled>
                          等待授权
                        </button>
                      </div>
                    )}
                    {role === "controlled" && p.state === "pending" && p.connected_online && (
                      <div className="actions">
                        <button
                          className="btn-approve"
                          onClick={() => allowPeer(p.id)}
                        >
                          允许
                        </button>
                        <button
                          className="btn-ghost"
                          onClick={() => denyPeer(p.id)}
                        >
                          拒绝
                        </button>
                      </div>
                    )}
                    <div className="actions">
                      <button
                        className="btn-danger"
                        onClick={() => removePeer(p.id)}
                      >
                        移除设备
                      </button>
                    </div>
                    {p.last_error === "fingerprint mismatch" && (
                      <div className="actions">
                        <button
                          className="btn-approve"
                          onClick={() => clearTrust(p.id)}
                        >
                          重新授权
                        </button>
                        {role === "controller" && p.discovery_online && (
                          <button
                            className="btn-ghost"
                            onClick={() => connectPeer(p.id)}
                          >
                            重新连接
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                ))
              )}
            </div>
          </section>
        </main>
      ) : (
        <main className="settings-layout">
          <section className="panel settings-panel">
            <div className="settings-header">
              <div>
                <h2>设置</h2>
                <div className="small">权限状态与功能开关</div>
              </div>
              <button className="btn-ghost" onClick={loadPermissionStatus} disabled={permissionLoading}>
                {permissionLoading ? "检测中..." : "重新检测"}
              </button>
            </div>

            <div className="settings-grid">
              <div className="permission-card">
                <div className="permission-title">权限状态</div>
                <div className="permission-grid">
                  <div className="small">运行权限</div>
                  <div>{permission ? (permission.is_admin ? "管理员" : "标准用户") : "检测中"}</div>
                  <div className="small">剪贴板</div>
                  <div>{permission ? (permission.clipboard_ok ? "可用" : "不可用") : "检测中"}</div>
                </div>
                {permission?.clipboard_error && (
                  <div className="small error">{permission.clipboard_error}</div>
                )}
                <div className="permission-actions">
                  {!permission?.is_admin && permission?.platform === "windows" && (
                    <button onClick={relaunchAsAdmin}>以管理员模式重启</button>
                  )}
                </div>
                <div className="small">
                  UAC 提示界面与管理员窗口无法被标准权限进程控制。
                </div>
              </div>

              <div className="capabilities">
                <div className="cap-title">功能开关</div>
                <label className="cap-toggle">
                  <input
                    type="checkbox"
                    checked={allowControl}
                    onChange={(e) =>
                      updateToggle(STORAGE.allowControl, e.target.checked, setAllowControl)
                    }
                  />
                  允许作为控制端
                </label>
                <label className="cap-toggle">
                  <input
                    type="checkbox"
                    checked={allowControlled}
                    onChange={(e) =>
                      updateToggle(
                        STORAGE.allowControlled,
                        e.target.checked,
                        setAllowControlled
                      )
                    }
                  />
                  允许作为被控端
                </label>
                <label className="cap-toggle">
                  <input
                    type="checkbox"
                    checked={allowClipboard}
                    onChange={(e) =>
                      updateToggle(
                        STORAGE.allowClipboard,
                        e.target.checked,
                        setAllowClipboard
                      )
                    }
                  />
                  允许剪贴板同步
                </label>
                <label className="cap-toggle">
                  <input
                    type="checkbox"
                    checked={allowStream}
                    onChange={(e) =>
                      updateToggle(STORAGE.allowStream, e.target.checked, setAllowStream)
                    }
                  />
                  允许窗口流化
                </label>
                <div className="small">
                  当前仅本地记录，控制逻辑后续接入。
                </div>
              </div>

              <div className="capabilities">
                <div className="cap-title">输入回报率</div>
                <div className="small">远程鼠标发送频率（控制端生效）</div>
                <div className="rate-row">
                  <input
                    type="range"
                    min={125}
                    max={1000}
                    step={25}
                    value={mouseRateHz}
                    onChange={(e) => setMouseRateHz(Number(e.target.value))}
                  />
                  <div className="rate-value">{mouseRateHz} Hz</div>
                </div>
                <div className="small">默认 125 Hz，最高 1000 Hz。</div>
              </div>
            </div>
          </section>
        </main>
      )}

      {showPermissionGuide && (
        <div className="modal-backdrop">
          <div className="modal">
            <div className="modal-title">权限提示</div>
            <div className="modal-body">
              <div>标准权限可正常发现、授权与剪贴板同步。</div>
              <div>控制管理员权限窗口或 UAC 界面需要以管理员模式运行。</div>
              <div>某些安全软件可能阻止全局输入注入。</div>
            </div>
            <label className="remember">
              <input
                type="checkbox"
                checked={suppressPermissionGuide}
                onChange={(e) => setSuppressPermissionGuide(e.target.checked)}
              />
              不再提示
            </label>
            <div className="modal-actions">
              <button className="btn-ghost" onClick={closePermissionGuide}>
                继续标准模式
              </button>
              {!permission?.is_admin && permission?.platform === "windows" && (
                <button onClick={relaunchAsAdmin}>以管理员模式重启</button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
