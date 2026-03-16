import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type PeerInfo = {
  id: string;
  name: string;
  addr: string;
  state: string;
  caps: number;
  online: boolean;
};

type AppRole = "controller" | "controlled";

export default function App() {
  const [role, setRole] = useState<AppRole>("controlled");
  const [code, setCode] = useState("");
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [lastSync, setLastSync] = useState<string>("-");

  const totalOnline = useMemo(
    () => peers.filter((p) => p.online).length,
    [peers]
  );

  const hasPending = useMemo(
    () => peers.some((p) => p.state === "Pending" && p.online),
    [peers]
  );

  const discoveredPeers = useMemo(
    () => peers.filter((p) => p.state === "Discovered" && p.online),
    [peers]
  );

  useEffect(() => {
    const tick = async () => {
      try {
        const list = await invoke<PeerInfo[]>("list_peers");
        setPeers(list);
        setLastSync(new Date().toLocaleTimeString());
      } catch {
        // ignore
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
  }, [role]);

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) return;
    await invoke("set_pair_code", { code: trimmed });
  };

  const connectPeer = async (peerId: string) => {
    await invoke("connect_peer", { peerId });
  };

  const allowPeer = async (peerId: string) => {
    await invoke("allow_peer", { peerId });
  };

  const denyPeer = async (peerId: string) => {
    await invoke("deny_peer", { peerId });
  };

  const removePeer = async (peerId: string) => {
    await invoke("remove_peer", { peerId });
  };

  return (
    <div className="app">
      <header className="header">
        <div className="brand">
          <h1>HyperIO</h1>
          <span>连接控制台 · 发现与授权</span>
        </div>
        <div className="pulse">在线 {totalOnline} / {peers.length}</div>
      </header>

      <main className="layout">
        <section className="panel">
          <h2>端角色</h2>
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
          <p className="small">
            控制端发起连接并请求授权，被控端接受/拒绝控制。
          </p>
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
        </section>

        <section className="panel">
          <h2>设备列表</h2>
          <div className="small">最近刷新：{lastSync}</div>
          <div className="devices">
            {peers.length === 0 ? (
              <div className="empty">暂无设备，确认两端网络与配对码一致。</div>
            ) : (
              peers.map((p) => (
                <div className="device" key={p.id}>
                  <div className="device-header">
                    <div className="device-name">{p.name}</div>
                    <div className={`badge ${p.online ? "online" : "offline"}`}>
                      {p.online ? "online" : "offline"}
                    </div>
                  </div>
                  <div className="meta">ID: {p.id}</div>
                  <div className="meta">ADDR: {p.addr}</div>
                  <div className="meta">STATE: {p.state}</div>
                  <div className="meta">CAPS: 0x{p.caps.toString(16)}</div>
                  {role === "controller" && p.state === "Discovered" && (
                    <div className="actions">
                      <button
                        className="btn-approve"
                        onClick={() => connectPeer(p.id)}
                        disabled={!p.online}
                      >
                        连接
                      </button>
                      <button className="btn-ghost" disabled>
                        未发起
                      </button>
                    </div>
                  )}
                  {role === "controller" && p.state === "Pending" && (
                    <div className="actions">
                      <button className="btn-approve" disabled>
                        已发起
                      </button>
                      <button className="btn-ghost" disabled>
                        等待授权
                      </button>
                    </div>
                  )}
                  {role === "controlled" && p.state === "Pending" && (
                    <div className="actions">
                      <button
                        className="btn-approve"
                        onClick={() => allowPeer(p.id)}
                        disabled={!p.online}
                      >
                        允许
                      </button>
                      <button
                        className="btn-ghost"
                        onClick={() => denyPeer(p.id)}
                        disabled={!p.online}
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
                </div>
              ))
            )}
          </div>
        </section>
      </main>
    </div>
  );
}
