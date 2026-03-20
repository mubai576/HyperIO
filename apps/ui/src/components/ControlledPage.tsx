import { useEffect, useMemo, useState } from "react";
import type { PeerInfo, RecentPeer } from "../types";
import { useToast } from "./ToastProvider";
import { pendingLabel } from "../utils";

type ControlledPageProps = {
  pendingPeers: PeerInfo[];
  controlledHistory: RecentPeer[];
  allowPeer: (peerId: string) => void;
  denyPeer: (peerId: string) => void;
  removeRecent: (peerId: string) => void;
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
  removeRecent,
}: ControlledPageProps) {
  const { showToast } = useToast();
  const [selectedRequestId, setSelectedRequestId] = useState<string | null>(
    null
  );
  const [selectedHistoryId, setSelectedHistoryId] = useState<string | null>(
    null
  );
  const [requestBusyId, setRequestBusyId] = useState<string | null>(null);
  const [historyBusyId, setHistoryBusyId] = useState<string | null>(null);

  useEffect(() => {
    if (pendingPeers.length === 0) {
      setSelectedRequestId(null);
      return;
    }

    const exists = pendingPeers.some((peer) => peer.id === selectedRequestId);
    if (!exists) {
      setSelectedRequestId(pendingPeers[0]?.id ?? null);
    }
  }, [pendingPeers, selectedRequestId]);

  useEffect(() => {
    if (controlledHistory.length === 0) {
      setSelectedHistoryId(null);
      return;
    }

    const exists = controlledHistory.some(
      (peer) => peer.id === selectedHistoryId
    );
    if (!exists) {
      setSelectedHistoryId(controlledHistory[0]?.id ?? null);
    }
  }, [controlledHistory, selectedHistoryId]);

  const activeRequest = useMemo(
    () =>
      pendingPeers.find((peer) => peer.id === selectedRequestId) ??
      pendingPeers[0] ??
      null,
    [pendingPeers, selectedRequestId]
  );

  const selectedHistory = useMemo(
    () =>
      controlledHistory.find((peer) => peer.id === selectedHistoryId) ??
      controlledHistory[0] ??
      null,
    [controlledHistory, selectedHistoryId]
  );

  const handleAllow = async () => {
    if (!activeRequest) return;
    setRequestBusyId(activeRequest.id);
    try {
      await allowPeer(activeRequest.id);
      showToast({
        tone: "success",
        message: `已允许 ${activeRequest.name} 接入当前设备。`,
      });
    } catch {
      showToast({
        tone: "error",
        message: `允许 ${activeRequest.name} 接入失败。`,
      });
    } finally {
      setRequestBusyId(null);
    }
  };

  const handleDeny = async () => {
    if (!activeRequest) return;
    setRequestBusyId(activeRequest.id);
    try {
      await denyPeer(activeRequest.id);
      showToast({
        tone: "success",
        message: `已拒绝 ${activeRequest.name} 的接入请求。`,
      });
    } catch {
      showToast({
        tone: "error",
        message: `拒绝 ${activeRequest.name} 的接入请求失败。`,
      });
    } finally {
      setRequestBusyId(null);
    }
  };

  const handleRemoveRecent = async (peer: RecentPeer) => {
    setHistoryBusyId(peer.id);
    try {
      removeRecent(peer.id);
      showToast({
        tone: "success",
        message: `已清除 ${peer.name} 的历史记录。`,
      });
    } finally {
      setHistoryBusyId(null);
    }
  };

  const requestBusy = activeRequest
    ? requestBusyId === activeRequest.id
    : false;

  return (
    <main className="controlled-shell mode-panel active">
      <section className="controlled-preview">
        <div className="controlled-header">
          <div>
            <div className="panel-title">被控端</div>
            <div className="panel-sub">
              在这里处理接入请求，并查看最近连接过当前设备的控制端记录。
            </div>
          </div>
          <div className="controlled-badge">
            {activeRequest ? `待处理 ${pendingPeers.length}` : "空闲"}
          </div>
        </div>

        <div className="controlled-card">
          {activeRequest ? (
            <>
              {pendingPeers.length > 1 ? (
                <div className="request-queue">
                  {pendingPeers.map((peer, index) => (
                    <button
                      key={peer.id}
                      className={`request-queue-item ${
                        activeRequest.id === peer.id ? "active" : ""
                      }`}
                      type="button"
                      disabled={requestBusyId != null}
                      onClick={() => setSelectedRequestId(peer.id)}
                    >
                      <span className="request-queue-index">{index + 1}</span>
                      <span className="request-queue-name">{peer.name}</span>
                    </button>
                  ))}
                </div>
              ) : null}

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
                {requestBusy
                  ? "正在处理当前请求，请稍候。"
                  : `${pendingLabel(activeRequest)}。允许后，对端即可控制当前设备。`}
              </div>

              <div className="controlled-actions">
                <button
                  className="btn ghost"
                  type="button"
                  disabled={requestBusy}
                  onClick={() => void handleDeny()}
                >
                  {requestBusy ? "处理中..." : "拒绝"}
                </button>
                <button
                  className="btn"
                  type="button"
                  disabled={requestBusy}
                  onClick={() => void handleAllow()}
                >
                  {requestBusy ? "处理中..." : "允许"}
                </button>
              </div>
            </>
          ) : (
            <div className="empty-box large">当前没有等待处理的控制请求。</div>
          )}
        </div>

        <div className="connected-history">
          <div className="section-inline-head">
            <div className="history-title">连接过的设备</div>
            <div className="history-meta">共 {controlledHistory.length} 条</div>
          </div>

          {controlledHistory.length === 0 ? (
            <div className="empty-box">暂无历史记录。</div>
          ) : (
            <>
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
                    <div className="device-actions">
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        onClick={() => setSelectedHistoryId(peer.id)}
                      >
                        {selectedHistory?.id === peer.id
                          ? "已选中"
                          : "查看记录"}
                      </button>
                      <button
                        className="btn tiny-btn ghost"
                        type="button"
                        disabled={historyBusyId === peer.id}
                        onClick={() => void handleRemoveRecent(peer)}
                      >
                        {historyBusyId === peer.id ? "清除中..." : "清除记录"}
                      </button>
                    </div>
                  </div>
                ))}
              </div>

              {selectedHistory ? (
                <div className="history-detail-card">
                  <div className="history-detail-head">
                    <div>
                      <div className="history-title">
                        {selectedHistory.name}
                      </div>
                      <div className="history-meta">{selectedHistory.addr}</div>
                    </div>
                    <button
                      className="btn tiny-btn ghost"
                      type="button"
                      disabled={historyBusyId === selectedHistory.id}
                      onClick={() => void handleRemoveRecent(selectedHistory)}
                    >
                      {historyBusyId === selectedHistory.id
                        ? "清除中..."
                        : "清除此记录"}
                    </button>
                  </div>
                  <div className="history-detail-grid">
                    <div className="empty-box">
                      <strong>设备 ID</strong>
                      <div className="history-meta">{selectedHistory.id}</div>
                    </div>
                    <div className="empty-box">
                      <strong>最近接入</strong>
                      <div className="history-meta">
                        {formatTimestamp(selectedHistory.lastSeen)}
                      </div>
                    </div>
                  </div>
                </div>
              ) : null}
            </>
          )}
        </div>
      </section>
    </main>
  );
}
