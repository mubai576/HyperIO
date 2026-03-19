import type { PeerInfo, RecentPeer } from "../types";
import { pendingLabel } from "../utils";

type ControlledPageProps = {
  pendingPeers: PeerInfo[];
  controlledHistory: RecentPeer[];
  allowPeer: (peerId: string) => void;
  denyPeer: (peerId: string) => void;
};

const formatTimestamp = (ts: number) =>
  new Date(ts).toLocaleString([], {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });

export function ControlledPage({ pendingPeers, controlledHistory, allowPeer, denyPeer }: ControlledPageProps) {
  return (
    <main className="page controlled-page">
      <section className="controlled-stage">
        <div className="controlled-panel-shell">
          <div className="panel controlled-panel">
            <div className="controlled-header-bar">
              <div>
                <h2>被控端</h2>
                <div className="muted">仅保留接入请求信息与授权操作</div>
              </div>
              <div className="pill subtle good">等待确认</div>
            </div>

            {pendingPeers.length === 0 ? (
              <div className="empty-box large">当前没有等待处理的控制请求。</div>
            ) : (
              <div className="request-list">
                {pendingPeers.map((peer) => (
                  <div className="request-card highlight" key={peer.id}>
                    <div className="request-title">{peer.name} 请求控制此设备</div>
                    <div className="peer-meta mono">来源 IP: {peer.addr}</div>
                    <div className="peer-meta mono">设备 ID: {peer.id}</div>
                    <div className="request-tags">
                      <span className="request-chip">键鼠控制</span>
                      <span className="request-chip">剪贴板同步</span>
                    </div>
                    <div className="muted">{pendingLabel(peer)}。允许后，对端可控制当前设备。</div>
                    <div className="action-row right">
                      <button className="btn-secondary" onClick={() => denyPeer(peer.id)}>
                        拒绝
                      </button>
                      <button className="btn-primary" onClick={() => allowPeer(peer.id)}>
                        允许
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="panel controlled-history-panel">
            <div className="surface-title">连接过的设备</div>
            {controlledHistory.length === 0 ? (
              <div className="empty-box">暂无历史记录。</div>
            ) : (
              <div className="history-list">
                {controlledHistory.map((peer) => (
                  <div className="history-item" key={peer.id}>
                    <div className="history-main">
                      <div className="peer-name">{peer.name}</div>
                      <div className="peer-meta">{peer.addr}</div>
                      <div className="peer-meta">上次连接：{formatTimestamp(peer.lastSeen)}</div>
                    </div>
                    <button className="btn-secondary compact">查看记录</button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </section>
    </main>
  );
}
