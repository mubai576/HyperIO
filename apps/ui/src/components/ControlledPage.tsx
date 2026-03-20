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

export function ControlledPage({
  pendingPeers,
  controlledHistory,
  allowPeer,
  denyPeer,
}: ControlledPageProps) {
  const activeRequest = pendingPeers[0] ?? null;

  return (
    <main className="controlled-shell mode-panel active">
      <section className="controlled-preview">
        <div className="controlled-header">
          <div>
            <div className="panel-title">被控端</div>
            <div className="panel-sub">
              这里集中处理接入请求，并查看最近连接过当前设备的控制端。
            </div>
          </div>
          <div className="controlled-badge">
            {activeRequest ? "等待确认" : "空闲"}
          </div>
        </div>

        <div className="controlled-card">
          {activeRequest ? (
            <>
              <div className="controlled-request">
                <div className="request-title">
                  {activeRequest.name} 请求控制此设备
                </div>
                <div className="request-meta">
                  来源 IP: {activeRequest.addr}
                </div>
                <div className="request-meta">设备 ID: {activeRequest.id}</div>
              </div>

              <div className="request-capabilities">
                <span className="request-chip">键鼠控制</span>
                <span className="request-chip">剪贴板同步</span>
              </div>

              <div className="request-tip">
                {pendingLabel(activeRequest)}。允许后，对端即可控制当前设备。
              </div>

              <div className="controlled-actions">
                <button
                  className="btn ghost"
                  type="button"
                  onClick={() => denyPeer(activeRequest.id)}
                >
                  拒绝
                </button>
                <button
                  className="btn"
                  type="button"
                  onClick={() => allowPeer(activeRequest.id)}
                >
                  允许
                </button>
              </div>
            </>
          ) : (
            <div className="empty-box large">当前没有等待处理的控制请求。</div>
          )}
        </div>

        <div className="connected-history">
          <div className="history-title">连接过的设备</div>
          {controlledHistory.length === 0 ? (
            <div className="empty-box">暂无历史记录。</div>
          ) : (
            <div className="history-list">
              {controlledHistory.map((peer) => (
                <div className="history-item" key={peer.id}>
                  <div className="history-main">
                    <div className="history-name">{peer.name}</div>
                    <div className="history-meta">{peer.addr}</div>
                    <div className="history-meta">
                      上次连接 {formatTimestamp(peer.lastSeen)}
                    </div>
                  </div>
                  <button className="btn tiny-btn ghost" type="button">
                    查看记录
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </main>
  );
}
