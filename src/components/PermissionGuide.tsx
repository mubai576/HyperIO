import type { PermissionStatus } from "../types";

type PermissionGuideProps = {
  permission: PermissionStatus | null;
  suppressPermissionGuide: boolean;
  setSuppressPermissionGuide: (next: boolean) => void;
  closePermissionGuide: () => void;
  relaunchAsAdmin: () => void;
};

export function PermissionGuide({
  permission,
  suppressPermissionGuide,
  setSuppressPermissionGuide,
  closePermissionGuide,
  relaunchAsAdmin,
}: PermissionGuideProps) {
  return (
    <div className="modal-backdrop">
      <div className="modal">
        <div className="modal-title">权限提示</div>
        <div className="modal-body">
          <div>标准权限下可以正常发现设备、处理授权请求和同步剪贴板。</div>
          <div>
            如果要控制管理员权限窗口或穿过 UAC 界面，通常需要以管理员模式运行。
          </div>
          <div>
            部分安全软件可能会拦截全局输入注入，这是系统层面的常见限制。
          </div>
        </div>
        <label className="check-row">
          <input
            type="checkbox"
            checked={suppressPermissionGuide}
            onChange={(e) => setSuppressPermissionGuide(e.target.checked)}
          />
          不再提示
        </label>
        <div className="action-row right">
          <button className="btn ghost" onClick={closePermissionGuide}>
            继续标准模式
          </button>
          {!permission?.is_admin && permission?.platform === "windows" ? (
            <button className="btn primary" onClick={relaunchAsAdmin}>
              以管理员模式重启
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}
