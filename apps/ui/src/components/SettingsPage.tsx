import type { PermissionStatus } from "../types";

type SettingsPageProps = {
  permission: PermissionStatus | null;
  permissionLoading: boolean;
  loadPermissionStatus: () => void;
  runAsAdmin: boolean;
  toggleAdminMode: (next: boolean) => Promise<void>;
  launchOnBoot: boolean;
  setLaunchOnBoot: (next: boolean) => void;
  silentStart: boolean;
  setSilentStart: (next: boolean) => void;
  mouseRateHz: number;
  setMouseRateHz: (next: number) => void;
};

export function SettingsPage(props: SettingsPageProps) {
  const {
    permission,
    permissionLoading,
    loadPermissionStatus,
    runAsAdmin,
    toggleAdminMode,
    launchOnBoot,
    setLaunchOnBoot,
    silentStart,
    setSilentStart,
    mouseRateHz,
    setMouseRateHz,
  } = props;

  return (
    <main className="page settings-page">
      <section className="settings-shell">
        <div className="panel settings-header-panel">
          <div>
            <h2>设置</h2>
            <div className="muted">仅保留启动行为与输入回报率</div>
          </div>
          <button className="btn-secondary compact" onClick={loadPermissionStatus} disabled={permissionLoading}>
            {permissionLoading ? "检测中..." : "刷新状态"}
          </button>
        </div>

        <div className="panel settings-group-panel">
          <div className="surface-title">启动行为</div>

          <div className="settings-card">
            <div className="row-between">
              <div>
                <div className="surface-title">管理员模式运行</div>
                <div className="muted">下次启动时优先以管理员权限运行，打开后通常需要重启应用。</div>
              </div>
              <label className="switch">
                <input
                  type="checkbox"
                  checked={runAsAdmin}
                  onChange={(e) => {
                    void toggleAdminMode(e.target.checked);
                  }}
                />
                <span className="slider" />
              </label>
            </div>
            <div className="settings-meta">
              当前权限：{permission ? (permission.is_admin ? "管理员" : "标准用户") : "检测中"}
            </div>
            {permission?.clipboard_error && <div className="peer-error">{permission.clipboard_error}</div>}
          </div>

          <div className="settings-card">
            <div className="row-between">
              <div>
                <div className="surface-title">开机自启</div>
                <div className="muted">系统登录后自动启动 HyperIO，适合长期常驻协作场景。</div>
              </div>
              <label className="switch">
                <input type="checkbox" checked={launchOnBoot} onChange={(e) => setLaunchOnBoot(e.target.checked)} />
                <span className="slider" />
              </label>
            </div>
          </div>

          <div className="settings-card">
            <div className="row-between">
              <div>
                <div className="surface-title">静默启动</div>
                <div className="muted">启动后不主动展示主窗口，直接进入后台等待连接请求。</div>
              </div>
              <label className="switch">
                <input type="checkbox" checked={silentStart} onChange={(e) => setSilentStart(e.target.checked)} />
                <span className="slider" />
              </label>
            </div>
          </div>
        </div>

        <div className="panel settings-group-panel">
          <div className="surface-title">输入回报率</div>
          <div className="settings-card rate-card">
            <div>
              <div className="surface-title">鼠标回报率</div>
              <div className="muted">控制端发送远程鼠标事件的频率，频率越高，输入越细腻。</div>
            </div>
            <div className="rate-block">
              <input
                type="range"
                min={125}
                max={1000}
                step={25}
                value={mouseRateHz}
                onChange={(e) => setMouseRateHz(Number(e.target.value))}
              />
              <div className="rate-row">
                <span>125 Hz</span>
                <strong>{mouseRateHz} Hz</strong>
                <span>1000 Hz</span>
              </div>
            </div>
          </div>
        </div>
      </section>
    </main>
  );
}
