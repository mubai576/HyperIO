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

export default function App() {
  const [code, setCode] = useState("");
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [lastSync, setLastSync] = useState<string>("-");

  const totalOnline = useMemo(
    () => peers.filter((p) => p.online).length,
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

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) return;
    await invoke("set_pair_code", { code: trimmed });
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
                </div>
              ))
            )}
          </div>
        </section>
      </main>
    </div>
  );
}
