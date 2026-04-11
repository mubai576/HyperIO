import type {
  CaptureCapabilities,
  CaptureProvider,
  InputMode,
  PermissionStatus,
} from "../types";

type SettingsPageProps = {
  permission: PermissionStatus | null;
  code: string;
  setCode: (next: string) => void;
  submitCode: () => void;
  runAsAdmin: boolean;
  toggleAdminMode: (next: boolean) => Promise<void>;
  launchOnBoot: boolean;
  setLaunchOnBoot: (next: boolean) => Promise<void>;
  silentStart: boolean;
  setSilentStart: (next: boolean) => Promise<void>;
  mouseRateHz: number;
  setMouseRateHz: (next: number) => void;
  inputMode: InputMode;
  setInputMode: (next: InputMode) => void;
  captureProvider: CaptureProvider;
  setCaptureProvider: (next: CaptureProvider) => void;
  captureCapabilities: CaptureCapabilities;
  captureProviderError?: string | null;
  settingsBusy: boolean;
};

export function SettingsPage(props: SettingsPageProps) {
  const {
    permission,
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
    inputMode,
    setInputMode,
    captureProvider,
    setCaptureProvider,
    captureCapabilities,
    captureProviderError,
    settingsBusy,
  } = props;
  const defaultCapturePath =
    captureProvider === "metadata_only"
      ? "metadata_only / no video"
      : captureCapabilities.windows_graphics_capture_supported &&
          captureCapabilities.windows_graphics_capture_ready
        ? "WGC"
        : "GDI fallback";

  return (
    <main className="settings-shell mode-panel active">
      <section className="settings-preview">
        <div className="settings-group">
          <div className="settings-group-head">
            <div className="settings-group-title">HyperIO 设置</div>
          </div>

          <div className="pair-card">
            <div className="pair-card-head">
              <div className="pair-card-title">当前配对码</div>
            </div>

            <div className="pair-inline-row">
              <input
                type="text"
                placeholder="输入 6 位数字"
                value={code}
                maxLength={6}
                onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
              />
              <button
                className="btn ghost tiny-btn"
                type="button"
                onClick={submitCode}
                disabled={settingsBusy}
              >
                应用
              </button>
            </div>
          </div>
        </div>

        <div className="settings-group">
          <div className="settings-group-head">
            <div className="settings-group-title">启动行为</div>
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">以管理员模式运行</div>
              <div className="setting-desc">
                下次启动时优先以管理员权限运行。启用后通常需要重新启动应用。
              </div>
              <div className="setting-note">
                当前权限：
                {permission
                  ? permission.is_admin
                    ? "管理员"
                    : "标准用户"
                  : "检测中"}
              </div>
            </div>
            <label className="switch">
              <input
                type="checkbox"
                checked={runAsAdmin}
                disabled={settingsBusy}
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
              <div className="setting-desc">
                系统登录后自动启动 HyperIO，适合长期常驻协作场景。
              </div>
            </div>
            <label className="switch">
              <input
                type="checkbox"
                checked={launchOnBoot}
                disabled={settingsBusy}
                onChange={(e) => {
                  void setLaunchOnBoot(e.target.checked);
                }}
              />
              <span className="slider" />
            </label>
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">静默启动</div>
              <div className="setting-desc">
                启动后不主动显示主窗口，直接进入后台等待连接请求。
              </div>
            </div>
            <label className="switch">
              <input
                type="checkbox"
                checked={silentStart}
                disabled={settingsBusy}
                onChange={(e) => {
                  void setSilentStart(e.target.checked);
                }}
              />
              <span className="slider" />
            </label>
          </div>

          {permission?.clipboard_error ? (
            <div className="inline-error">{permission.clipboard_error}</div>
          ) : null}
        </div>

        <div className="settings-group">
          <div className="settings-group-title">输入模式</div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">窗口流化输入模式</div>
              <div className="setting-desc">
                启用后使用虚拟光标和窗口流化输入路径，不再依赖旧的固定点锁定策略。
              </div>
            </div>
            <label className="switch">
              <input
                type="checkbox"
                checked={inputMode === "window_streaming"}
                disabled={settingsBusy}
                onChange={(e) => {
                  setInputMode(
                    e.target.checked ? "window_streaming" : "remote_control"
                  );
                }}
              />
              <span className="slider" />
            </label>
          </div>
        </div>

        <div className="settings-group">
          <div className="settings-group-title">捕获 Provider</div>

          <div className="setting-row">
            <div className="setting-copy">
              <div className="setting-name">窗口捕获后端</div>
              <div className="setting-desc">
                默认优先尝试 Windows Graphics
                Capture；当前机器不支持时会自动回退到 GDI 预览。Metadata Only
                仅用于调试或占位。
              </div>
            </div>
            <select
              className="provider-select"
              value={captureProvider}
              disabled={settingsBusy}
              onChange={(e) =>
                setCaptureProvider(e.target.value as CaptureProvider)
              }
            >
              <option value="windows_graphics_capture">
                Windows Graphics Capture
              </option>
              <option value="metadata_only">Metadata Only</option>
            </select>
          </div>
          <div className="setting-note">默认链路：{defaultCapturePath}</div>
          <div className="setting-note">
            WGC{" "}
            {captureCapabilities.windows_graphics_capture_supported &&
            captureCapabilities.windows_graphics_capture_ready
              ? "ready"
              : captureCapabilities.windows_graphics_capture_supported
                ? "supported_but_not_ready"
                : `unavailable${
                    captureCapabilities.windows_graphics_capture_reason
                      ? ` (${captureCapabilities.windows_graphics_capture_reason})`
                      : ""
                  }`}
          </div>
          <div className="setting-note">
            Native H.265{" "}
            {captureCapabilities.native_streaming_supported &&
            captureCapabilities.native_streaming_ready
              ? "ready"
              : captureCapabilities.native_streaming_supported
                ? "supported_but_not_ready"
                : `unavailable${
                    captureCapabilities.native_streaming_reason
                      ? ` (${captureCapabilities.native_streaming_reason})`
                      : ""
                  }`}
          </div>
          <div className="setting-note">
            Native Playback{" "}
            {captureCapabilities.native_playback_supported &&
            captureCapabilities.native_playback_ready
              ? "ready"
              : captureCapabilities.native_playback_supported
                ? "supported_but_not_ready"
                : `unavailable${
                    captureCapabilities.native_playback_reason
                      ? ` (${captureCapabilities.native_playback_reason})`
                      : ""
                  }`}
          </div>
          {captureProviderError ? (
            <div className="inline-error">{captureProviderError}</div>
          ) : null}
        </div>

        <div className="settings-group">
          <div className="settings-group-title">输入回报率</div>

          <div className="rate-card">
            <div className="rate-copy">
              <div className="setting-name">鼠标回报率</div>
              <div className="setting-desc">
                控制端发送远程鼠标事件的频率。数值越高，输入越细腻，但开销也会更高。
              </div>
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
