import type { ReactNode } from "react";
import type { AppMode } from "../types";

type TopBarProps = {
  mode: AppMode;
  statusText: string;
  onModeChange: (mode: AppMode) => void;
  rightActions: ReactNode;
};

export function TopBar({ mode, statusText, onModeChange, rightActions }: TopBarProps) {
  return (
    <header className="topbar">
      <div className="topbar-left">
        <div className="brand-block">
          <div className="brand-mark">H</div>
          <div>
            <h1>HyperIO</h1>
            <div className="brand-subtitle">局域网跨设备协作</div>
          </div>
        </div>
        <div className="status-chip">
          <span className="status-dot" />
          {statusText}
        </div>
      </div>

      <nav className="mode-switch" aria-label="页面切换">
        <button className={mode === "controlled" ? "is-active" : ""} onClick={() => onModeChange("controlled")}>
          被控端
        </button>
        <button className={mode === "controller" ? "is-active" : ""} onClick={() => onModeChange("controller")}>
          控制端
        </button>
        <button className={mode === "settings" ? "is-active" : ""} onClick={() => onModeChange("settings")}>
          设置
        </button>
      </nav>

      <div className="topbar-right">{rightActions}</div>
    </header>
  );
}
