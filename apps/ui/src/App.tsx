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
};

type AppRole = "controller" | "controlled";
type PeerFilter = "all" | "online" | "pending";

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

export default function App() {
  const [role, setRole] = useState<AppRole>(() => loadRole());
  const [rememberPairCode, setRememberPairCode] = useState(true);
  const [code, setCode] = useState("");
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [lastSync, setLastSync] = useState<string>("-");
  const [recents, setRecents] = useState<RecentPeer[]>([]);
  const [filter, setFilter] = useState<PeerFilter>("all");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});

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

  const filteredPeers = useMemo(() => {
    switch (filter) {
      case "online":
        return peers.filter((p) => p.connected_online);
      case "pending":
        return peers.filter((p) => p.state === "pending");
      default:
        return peers;
    }
  }, [filter, peers]);

  const mismatchPeers = useMemo(
    () => peers.filter((p) => p.last_error === "fingerprint mismatch"),
    [peers]
  );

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
    invoke("set_role", { role }).catch(() => {
      // ignore
    });
    try {
      localStorage.setItem(STORAGE.role, role);
    } catch {
      // ignore
    }
  }, [role]);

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

  return (
    <div className="app">
      <header className="header">
        <div className="brand">
          <h1>HyperIO</h1>
          <span>连接控制台 · 发现与授权</span>
        </div>
        <div className="header-actions">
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
                        <div className="meta">ID: {r.id}</div>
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
                    <div className="device-name">{p.name}</div>
                    <div className="device-header-actions">
                      <div
                        className={`badge ${
                          p.last_error === "waiting_reconnect"
                            ? "waiting"
                            : p.connected_online
                            ? "online"
                            : p.discovery_online
                            ? "discovered"
                            : "offline"
                        }`}
                      >
                        {p.last_error === "waiting_reconnect"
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
                      <div className="meta">ID: {p.id}</div>
                      <div className="meta">ADDR: {p.addr}</div>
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
    </div>
  );
}
