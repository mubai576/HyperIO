import type { PeerFilter, PeerInfo, RecentPeer } from "../types";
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
  filter: PeerFilter;
  setPeerFilter: (next: PeerFilter) => void;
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
    filter,
    setPeerFilter,
    filteredPeers,
    collapsed,
    toggleCollapsed,
    disconnectPeer,
    removePeer,
  } = props;

  const selectedPeer = filteredPeers.find((peer) => !isPendingPeer(peer)) ?? filteredPeers[0] ?? null;
  const selectedSide = selectedPeer?.connected_online ? "右侧" : selectedPeer?.discovery_online ? "上方" : "未放置";
  const selectedAnchor = "DESKTOP-ALPHA";

  return (
    <main className="page controller-page">
      <section className="panel side-panel">
        <div className="section-head">
          <div>
            <h2>设备</h2>
            <div className="muted">控制端设备列表与连接动作</div>
          </div>
          <div className="pill subtle">{lastSync}</div>
        </div>

        <div className="card-stack">
          <div className="surface compact-surface">
            <div className="row-between">
              <div className="surface-title">配对码</div>
              <button className="btn-link" onClick={submitCode}>
                应用
              </button>
            </div>
            <div className="code-row">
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
          </div>

          {mismatchPeers.length > 0 && (
            <div className="surface alert-surface compact-surface">
              <div className="surface-title">设备身份变化</div>
              <div className="muted">证书指纹变化的设备需要重新授权。</div>
              <div className="action-column">
                {mismatchPeers.map((peer) => (
                  <button key={peer.id} className="btn-primary" onClick={() => clearTrust(peer.id)}>
                    重新授权 · {peer.name}
                  </button>
                ))}
              </div>
            </div>
          )}

          <div className={`device-card-preview active ${!selectedPeer ? "is-empty" : ""}`}>
            <div className="device-headline">
              <div className="device-title-block">
                <div className="peer-name">DESKTOP-ALPHA</div>
                <div className="peer-meta mono">ID: 当前设备</div>
              </div>
              <span className="device-tag online">本机</span>
            </div>
            <div className="peer-meta mono">1920 x 1080 · 100%</div>
            <div className="device-action-row">
              <button className="btn-tiny solid" disabled>
                当前控制端
              </button>
              <button className="btn-tiny ghost">布局基准</button>
            </div>
          </div>

          {filteredPeers.length === 0 ? (
            <div className="empty-box">暂无设备，确认网络与配对码一致。</div>
          ) : (
            filteredPeers.map((peer) => {
              const statusClass = isPendingPeer(peer)
                ? "pending"
                : peer.connected_online
                ? "online"
                : peer.discovery_online
                ? "discovered"
                : "offline";
              const statusText = isPendingPeer(peer)
                ? "待授权"
                : peer.connected_online
                ? "在线"
                : peer.discovery_online
                ? "已发现"
                : "离线";

              return (
                <div className={`device-card-preview ${collapsed[peer.id] ? "collapsed" : ""}`} key={peer.id}>
                  <div className="device-headline">
                    <div className="device-title-block">
                      <div className="peer-name">{peer.name}</div>
                      <div className="peer-meta mono">ID: {peer.id}</div>
                    </div>
                    <span className={`device-tag ${statusClass}`}>{statusText}</span>
                  </div>

                  {!collapsed[peer.id] && (
                    <>
                      <div className="peer-meta mono">{screenLabel(peer)} · {peer.addr}</div>
                      <div className="peer-meta">
                        状态：
                        {peer.last_error
                          ? peerErrorLabel(peer.last_error)
                          : isPendingPeer(peer)
                          ? "对端已发起接入请求"
                          : peer.connected_online
                          ? "已授权，可建立远程控制"
                          : peer.discovery_online
                          ? "已发现，可发起连接"
                          : "设备离线，保留历史信任记录"}
                      </div>
                    </>
                  )}

                  <div className="device-action-row">
                    {isPendingPeer(peer) ? (
                      <>
                        <button className="btn-tiny solid" onClick={() => connectPeer(peer.id)}>
                          查看请求
                        </button>
                        <button className="btn-tiny ghost" onClick={() => toggleCollapsed(peer.id)}>
                          {collapsed[peer.id] ? "展开" : "收起"}
                        </button>
                      </>
                    ) : peer.connected_online ? (
                      <>
                        <button className="btn-tiny solid" onClick={() => disconnectPeer(peer.id)}>
                          断开
                        </button>
                        <button className="btn-tiny ghost" onClick={() => removePeer(peer.id)}>
                          移除
                        </button>
                      </>
                    ) : peer.discovery_online ? (
                      <>
                        <button className="btn-tiny solid" onClick={() => connectPeer(peer.id)}>
                          连接
                        </button>
                        <button className="btn-tiny ghost" onClick={() => toggleCollapsed(peer.id)}>
                          {collapsed[peer.id] ? "展开" : "详情"}
                        </button>
                      </>
                    ) : (
                      <>
                        <button className="btn-tiny ghost" onClick={() => toggleCollapsed(peer.id)}>
                          {collapsed[peer.id] ? "展开" : "详情"}
                        </button>
                        <button className="btn-tiny ghost" onClick={() => removePeer(peer.id)}>
                          清除
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })
          )}

          <div className="surface compact-surface">
            <div className="row-between">
              <div className="surface-title">最近设备</div>
              <button className="btn-link" onClick={clearRecents}>清空</button>
            </div>
            {recents.length === 0 ? (
              <div className="empty-box">暂无记录。</div>
            ) : (
              <div className="recent-list compact">
                {recents.map((peer) => {
                  const current = peers.find((item) => item.id === peer.id);
                  const canConnect = current && current.state === "discovered" && current.discovery_online;
                  return (
                    <div className="recent-item" key={peer.id}>
                      <div>
                        <div className="peer-name">{peer.name}</div>
                        <div className="peer-meta">{formatTimestamp(peer.lastSeen)}</div>
                      </div>
                      <button className="btn-secondary compact" disabled={!canConnect} onClick={() => connectPeer(peer.id)}>
                        连接
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </section>

      <section className="panel main-panel">
        <div className="section-head">
          <div>
            <h2>屏幕布局</h2>
            <div className="muted">拖动屏幕调整相对位置，靠近边缘时自动吸附并形成连接</div>
          </div>
          <div className="filter-row compact-filter">
            <button className={filter === "all" ? "is-active" : ""} onClick={() => setPeerFilter("all")}>全部</button>
            <button className={filter === "online" ? "is-active" : ""} onClick={() => setPeerFilter("online")}>在线</button>
            <button className={filter === "pending" ? "is-active" : ""} onClick={() => setPeerFilter("pending")}>待授权</button>
          </div>
        </div>

        <div className="canvas-toolbar">
          <div className="legend"><span className="legend-dot primary" />主显示器</div>
          <div className="legend"><span className="legend-dot crossing" />吸附连接</div>
          <div className="canvas-copy">初始化会居中平铺，拖动过程中实时吸附</div>
        </div>

        <div className="selection-bar">
          <div className="selection-main">
            <div className="selection-title">当前选中</div>
            <div className="selection-name">{selectedPeer?.name ?? "未选择设备"}</div>
          </div>
          <div className="selection-meta">
            <span>锚点 <strong>{selectedAnchor}</strong></span>
            <span>接触边 <strong>{selectedSide}</strong></span>
            <span>共享边长 <strong>{selectedPeer ? "112 px" : "--"}</strong></span>
          </div>
        </div>

        <div className="layout-canvas rich">
          <div className="grid-bg-overlay" />
          <div className="origin-tag">主显示器锚点</div>
          <div className="layout-screen primary-screen rich-screen">
            <div className="screen-index">1</div>
            <span>DESKTOP-ALPHA</span>
            <strong>1920 x 1080</strong>
            <div className="screen-tag local">主显示器</div>
          </div>

          {filteredPeers.slice(0, 3).map((peer, index) => (
            <div className={`layout-screen ghost-screen rich-screen pos-${index}`} key={peer.id}>
              <div className="screen-index">{index + 2}</div>
              <span>{peer.name}</span>
              <strong>{screenLabel(peer)}</strong>
              <div className={`screen-tag ${isPendingPeer(peer) ? "pending" : peer.connected_online ? "" : "offline"}`}>
                {isPendingPeer(peer) ? "待授权" : peer.connected_online ? "已连接" : peer.discovery_online ? "可连接" : "离线"}
              </div>
            </div>
          ))}

          <div className="canvas-hint">布局编辑器下一步接入真实拖拽与保存逻辑。</div>
        </div>
      </section>
    </main>
  );
}
