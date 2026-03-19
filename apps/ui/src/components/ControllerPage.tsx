import type { PeerInfo, RecentPeer } from "../types";
import { isPendingPeer, peerErrorLabel, screenLabel } from "../utils";

type ControllerPageProps = {
  code: string;
  setCode: (next: string) => void;
  rememberPairCode: boolean;
  toggleRememberPairCode: () => void;
  submitCode: () => void;
  pendingPeers: PeerInfo[];
  discoveredPeers: PeerInfo[];
  mismatchPeers: PeerInfo[];
  clearTrust: (peerId: string) => void;
  recents: RecentPeer[];
  peers: PeerInfo[];
  clearRecents: () => void;
  connectPeer: (peerId: string) => void;
  lastSync: string;
  filteredPeers: PeerInfo[];
  collapsed: Record<string, boolean>;
  toggleCollapsed: (peerId: string) => void;
  disconnectPeer: (peerId: string) => void;
  removePeer: (peerId: string) => void;
};

const formatTimestamp = (ts: number) =>
  new Date(ts).toLocaleString([], {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });

const deviceStatus = (peer: PeerInfo) => {
  if (isPendingPeer(peer)) return { className: "pending", text: "待授权" };
  if (peer.connected_online) return { className: "online", text: "在线" };
  if (peer.discovery_online) return { className: "", text: "可连接" };
  return { className: "offline", text: "离线" };
};

const deviceSummary = (peer: PeerInfo) => {
  if (peer.last_error) return `状态：${peerErrorLabel(peer.last_error)}`;
  if (isPendingPeer(peer)) return "状态：对端已发起接入请求";
  if (peer.connected_online) return "状态：已授权，可建立远程控制";
  if (peer.discovery_online) return "状态：已发现，可发起连接";
  return "状态：设备离线，保留历史信任记录";
};

export function ControllerPage(props: ControllerPageProps) {
  const {
    code,
    setCode,
    rememberPairCode,
    toggleRememberPairCode,
    submitCode,
    pendingPeers,
    discoveredPeers,
    mismatchPeers,
    clearTrust,
    recents,
    peers,
    clearRecents,
    connectPeer,
    lastSync,
    filteredPeers,
    collapsed,
    toggleCollapsed,
    disconnectPeer,
    removePeer,
  } = props;

  const selectedPeer = filteredPeers.find((peer) => !isPendingPeer(peer)) ?? filteredPeers[0] ?? null;
  const selectedSide = selectedPeer?.connected_online ? "右侧" : selectedPeer?.discovery_online ? "上方" : "未放置";

  return (
    <main className="layout mode-panel active">
      <aside className="panel left">
        <div className="panel-title-row">
          <div>
            <div className="panel-title">设备</div>
            <div className="panel-sub">控制端设备列表与连接动作</div>
          </div>
          <div className="panel-badge">同步 {lastSync}</div>
        </div>

        <div className="pair-card">
          <div className="pair-card-head">
            <div className="pair-card-title">配对码</div>
            <button className="btn ghost tiny-btn" type="button" onClick={submitCode}>
              应用
            </button>
          </div>

          <div className="pair-code-row">
            <input
              type="text"
              placeholder="输入 6 位码"
              value={code}
              maxLength={6}
              onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
            />
          </div>

          <label className="check-row">
            <input type="checkbox" checked={rememberPairCode} onChange={toggleRememberPairCode} />
            记住配对码
          </label>

          <div className="pair-footnote">
            在线 {discoveredPeers.length} 台，待处理 {pendingPeers.length} 台
          </div>
        </div>

        {mismatchPeers.length > 0 && (
          <div className="warning-card">
            <div className="warning-title">设备身份变化</div>
            <div className="warning-copy">证书指纹变化的设备需要重新授权。</div>
            <div className="warning-actions">
              {mismatchPeers.map((peer) => (
                <button key={peer.id} className="btn ghost tiny-btn" type="button" onClick={() => clearTrust(peer.id)}>
                  重新授权 · {peer.name}
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="device-list">
          <div className="device-card active">
            <div className="device-head">
              <div className="device-name">DESKTOP-ALPHA</div>
              <span className="tag online">本机</span>
            </div>
            <div className="device-meta">ID: 当前设备</div>
            <div className="device-meta">1920 x 1080 · 100%</div>
            <div className="device-actions">
              <button className="btn tiny-btn" type="button" disabled>
                当前控制端
              </button>
              <button className="btn tiny-btn ghost" type="button">
                布局基准
              </button>
            </div>
          </div>

          {filteredPeers.length === 0 ? (
            <div className="empty-box">暂无设备，请确认网络与配对码一致。</div>
          ) : (
            filteredPeers.map((peer) => {
              const status = deviceStatus(peer);
              const isCollapsed = collapsed[peer.id];
              const isSelected = selectedPeer?.id === peer.id;
              const isMuted = !isPendingPeer(peer) && !peer.connected_online && !peer.discovery_online;

              return (
                <div className={`device-card ${isSelected ? "active" : ""} ${isMuted ? "muted" : ""}`} key={peer.id}>
                  <div className="device-head">
                    <div className="device-name">{peer.name}</div>
                    <span className={`tag ${status.className}`}>{status.text}</span>
                  </div>

                  <div className="device-meta">ID: {peer.id}</div>
                  <div className="device-meta">
                    {screenLabel(peer)} · {peer.addr}
                  </div>

                  {!isCollapsed && <div className="device-meta">{deviceSummary(peer)}</div>}

                  <div className="device-actions">
                    {isPendingPeer(peer) ? (
                      <>
                        <button className="btn tiny-btn" type="button" onClick={() => connectPeer(peer.id)}>
                          查看请求
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => toggleCollapsed(peer.id)}>
                          {isCollapsed ? "展开" : "收起"}
                        </button>
                      </>
                    ) : peer.connected_online ? (
                      <>
                        <button className="btn tiny-btn" type="button" onClick={() => disconnectPeer(peer.id)}>
                          断开
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => removePeer(peer.id)}>
                          移除
                        </button>
                      </>
                    ) : peer.discovery_online ? (
                      <>
                        <button className="btn tiny-btn" type="button" onClick={() => connectPeer(peer.id)}>
                          连接
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => toggleCollapsed(peer.id)}>
                          {isCollapsed ? "展开" : "详情"}
                        </button>
                      </>
                    ) : (
                      <>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => toggleCollapsed(peer.id)}>
                          {isCollapsed ? "展开" : "详情"}
                        </button>
                        <button className="btn tiny-btn ghost" type="button" onClick={() => removePeer(peer.id)}>
                          清除
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>

        <div className="recent-section">
          <div className="section-inline-head">
            <div className="history-title">最近设备</div>
            <button className="btn ghost tiny-btn" type="button" onClick={clearRecents}>
              清空
            </button>
          </div>

          {recents.length === 0 ? (
            <div className="empty-box">暂无记录。</div>
          ) : (
            <div className="history-list">
              {recents.map((peer) => {
                const current = peers.find((item) => item.id === peer.id);
                const canConnect = !!current && current.state === "discovered" && current.discovery_online;
                return (
                  <div className="history-item" key={peer.id}>
                    <div className="history-main">
                      <div className="history-name">{peer.name}</div>
                      <div className="history-meta">{peer.addr}</div>
                      <div className="history-meta">上次连接 {formatTimestamp(peer.lastSeen)}</div>
                    </div>
                    <button className="btn tiny-btn ghost" type="button" disabled={!canConnect} onClick={() => connectPeer(peer.id)}>
                      再次连接
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </aside>

      <main className="panel canvas">
        <div className="panel-title">屏幕布局</div>
        <div className="panel-sub">拖动屏幕调整相对位置，靠近边缘时自动吸附并形成连接。</div>

        <div className="selection-bar">
          <div className="selection-main">
            <div className="selection-title">当前选中</div>
            <div className="selection-name">{selectedPeer?.name ?? "未选择设备"}</div>
          </div>
          <div className="selection-meta">
            <span>锚点 <strong>DESKTOP-ALPHA</strong></span>
            <span>接触边 <strong>{selectedSide}</strong></span>
            <span>共享边长 <strong>{selectedPeer ? "112 px" : "--"}</strong></span>
          </div>
        </div>

        <div className="canvas-area cross-enabled edge-enabled">
          <div className="grid-bg" />
          <div className="origin-tag">主显示器锚点</div>

          <div className="screen" data-device="alpha" style={{ left: 160, top: 208, width: 240, height: 136 }}>
            <div className="screen-index">1</div>
            <div className="screen-title">DESKTOP-ALPHA</div>
            <div className="screen-meta">1920 x 1080</div>
            <div className="screen-badge local">主显示器</div>
          </div>

          {filteredPeers.slice(0, 3).map((peer, index) => (
            <div
              className={`screen ${selectedPeer?.id === peer.id ? "is-selected" : ""}`}
              data-device={peer.id}
              key={peer.id}
              style={
                index === 0
                  ? { left: 430, top: 146, width: 198, height: 112 }
                  : index === 1
                    ? { left: 428, top: 336, width: 192, height: 120 }
                    : { left: 108, top: 66, width: 180, height: 120 }
              }
            >
              <div className="screen-index">{index + 2}</div>
              <div className="screen-title">{peer.name}</div>
              <div className="screen-meta">{screenLabel(peer)}</div>
              <div className={`screen-badge ${isPendingPeer(peer) ? "pending" : !peer.connected_online && !peer.discovery_online ? "offline" : ""}`}>
                {isPendingPeer(peer) ? "待授权" : peer.connected_online ? "右侧" : peer.discovery_online ? "可连接" : "离线"}
              </div>
            </div>
          ))}

          <div className="align-line x" />
          <div className="align-line y" />
          <div className="hint">布局编辑交互下一步再接入真实拖拽与保存逻辑，当前先按设计稿还原结构与视觉。</div>
        </div>
      </main>
    </main>
  );
}
