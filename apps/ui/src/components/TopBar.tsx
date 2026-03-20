import type { ReactNode } from "react";
import type { AppMode } from "../types";

type TopBarProps = {
  mode: AppMode;
  statusText: string;
  onModeChange: (mode: AppMode) => void;
  rightActions: ReactNode;
};

export function TopBar({
  mode,
  statusText,
  onModeChange,
  rightActions,
}: TopBarProps) {
  return (
    <header className="topbar">
      <div className="topbar-left">
        <div className="brand">
          <div className="brand-mark">H</div>
          <div className="brand-text">
            <div className="brand-name">HyperIO</div>
            <div className="brand-sub">局域网跨设备协作</div>
          </div>
        </div>

        <div className="top-status-stack">
          <div className="status-pill top-mode-status active">
            <span className="dot" />
            {statusText}
          </div>
        </div>
      </div>

      <div className="topbar-center">
        <nav className="mode-switch" aria-label="页面切换">
          <div
            className="mode-switch-pill"
            style={{
              transform:
                mode === "controlled"
                  ? "translateX(0%)"
                  : mode === "controller"
                    ? "translateX(100%)"
                    : "translateX(200%)",
            }}
          />
          <button
            className={`mode-btn ${mode === "controlled" ? "active" : ""}`}
            onClick={() => onModeChange("controlled")}
          >
            被控端
          </button>
          <button
            className={`mode-btn ${mode === "controller" ? "active" : ""}`}
            onClick={() => onModeChange("controller")}
          >
            控制端
          </button>
          <button
            className={`mode-btn ${mode === "settings" ? "active" : ""}`}
            onClick={() => onModeChange("settings")}
          >
            设置
          </button>
        </nav>
      </div>

      <div className="top-actions">{rightActions}</div>
    </header>
  );
}
