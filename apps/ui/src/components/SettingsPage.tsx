import type { PermissionStatus } from "../types";

type SettingsPageProps = {
  permission: PermissionStatus | null;
  permissionLoading: boolean;
  loadPermissionStatus: () => void;
  code: string;
  setCode: (next: string) => void;
  submitCode: () => void;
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
    code,
    setCode,
    submitCode,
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
    <main className="settings-shell mode-panel active">
      <section className="settings-preview">
        <div className="settings-group">
          <div className="settings-group-title">HyperIO设置</div>

          <div className="pair-card">
            <div className="pair-card-head">
              <div className="pair-card-title">当前配对码</div>
            </div>

            <div className="pair-inline-row">
              <input
                type="text"
                placeholder="输入 6 位码"
                value={code}
                maxLength={6}
                onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
              />
              <button className="btn ghost tiny-btn" type="button" onClick={submitCode}>
                应用
              </button>
            </div>
          </div>
        </div>

        <div className="settings-group">
          <div className="settings-group-head">
            <div className="settings-group-title">启动行为</div>
            <button className="btn ghost tiny-btn" type="button" onClick={loadPermissionStatus} disabled={permissionLoading}>
              {permissionLoading ? "检测中..." : "刷新状态"}
            </button>
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">管理员模式运行</div>
              <div className="setting-desc">下次启动时优先以管理员权限运行，打开后通常需要重启应用。</div>
              <div className="setting-note">当前权限：{permission ? (permission.is_admin ? "管理员" : "标准用户") : "检测中"}</div>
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

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">开机自启</div>
              <div className="setting-desc">系统登录后自动启动 HyperIO，适合长期常驻协作场景。</div>
            </div>
            <label className="switch">
              <input type="checkbox" checked={launchOnBoot} onChange={(e) => setLaunchOnBoot(e.target.checked)} />
              <span className="slider" />
            </label>
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">静默启动</div>
              <div className="setting-desc">启动后不主动显示主窗口，直接进入后台等待连接请求。</div>
            </div>
            <label className="switch">
              <input type="checkbox" checked={silentStart} onChange={(e) => setSilentStart(e.target.checked)} />
              <span className="slider" />
            </label>
          </div>

          {permission?.clipboard_error && <div className="inline-error">{permission.clipboard_error}</div>}
        </div>

        <div className="settings-group">
          <div className="settings-group-title">输入回报率</div>

          <div className="rate-card">
            <div className="rate-copy">
              <div className="setting-name">鼠标回报率</div>
              <div className="setting-desc">控制端发送远程鼠标事件的频率，频率越高，输入越细腻。</div>
            </div>

            <div className="rate-control">
              <input
                type="range"
                min={125}
                max={1000}
                step={25}
                value={mouseRateHz}
                onChange={(e) => setMouseRateHz(Number(e.target.value))}
              />
              <div className="rate-markers">
                <span>125 Hz</span>
                <span className="rate-value">{mouseRateHz} Hz</span>
                <span>1000 Hz</span>
              </div>
            </div>
          </div>
        </div>
      </section>
    </main>
  );
}
