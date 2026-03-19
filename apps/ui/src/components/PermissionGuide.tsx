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
          <div>标准权限可正常发现、授权与剪贴板同步。</div>
          <div>控制管理员权限窗口或 UAC 界面需要以管理员模式运行。</div>
          <div>某些安全软件可能阻止全局输入注入。</div>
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
          <button className="btn-secondary" onClick={closePermissionGuide}>
            继续标准模式
          </button>
          {!permission?.is_admin && permission?.platform === "windows" && (
            <button className="btn-primary" onClick={relaunchAsAdmin}>
              以管理员模式重启
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
