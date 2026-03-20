type LogViewerModalProps = {
  content: string;
  loading: boolean;
  autoRefresh: boolean;
  filterText: string;
  onFilterChange: (next: string) => void;
  onToggleAutoRefresh: (next: boolean) => void;
  onRefresh: () => void;
  onClear: () => void;
  onCopy: () => void;
  onOpenFile: () => void;
  onClose: () => void;
};

export function LogViewerModal(props: LogViewerModalProps) {
  const {
    content,
    loading,
    autoRefresh,
    filterText,
    onFilterChange,
    onToggleAutoRefresh,
    onRefresh,
    onClear,
    onCopy,
    onOpenFile,
    onClose,
  } = props;

  return (
    <div className="modal-backdrop">
      <div className="modal log-modal">
        <div className="panel-title-row">
          <div>
            <div className="modal-title">控制台日志</div>
            <div className="modal-body">
              按倒序显示最新 300 行日志，支持实时刷新、过滤和复制。
            </div>
          </div>
        </div>

        <div className="log-filter-row">
          <input
            className="log-filter-input"
            type="text"
            value={filterText}
            placeholder="筛选关键词"
            onChange={(e) => onFilterChange(e.target.value)}
          />
        </div>

        <div className="log-actions">
          <button
            className="btn ghost tiny-btn"
            type="button"
            onClick={onRefresh}
            disabled={loading}
          >
            {loading ? "刷新中..." : "刷新"}
          </button>
          <button
            className="btn ghost tiny-btn"
            type="button"
            onClick={onClear}
            disabled={loading}
          >
            清空日志
          </button>
          <button className="btn ghost tiny-btn" type="button" onClick={onCopy}>
            复制日志
          </button>
          <button
            className="btn ghost tiny-btn"
            type="button"
            onClick={onOpenFile}
          >
            打开文件
          </button>
          <label className="check-row log-toggle">
            <input
              type="checkbox"
              checked={autoRefresh}
              onChange={(e) => onToggleAutoRefresh(e.target.checked)}
            />
            实时刷新
          </label>
        </div>

        <pre className="log-console">{content || "暂无日志输出。"}</pre>

        <div className="action-row right">
          <button className="btn" type="button" onClick={onClose}>
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}
