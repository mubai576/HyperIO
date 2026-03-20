import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useToast } from "../components/ToastProvider";
import type { AppRole, PermissionStatus, StartupSettings } from "../types";
import { loadBool, STORAGE } from "../utils";

export function useSettingsState(role: AppRole) {
  const { showToast } = useToast();
  const [code, setCode] = useState("");
  const [permission, setPermission] = useState<PermissionStatus | null>(null);
  const [permissionLoading, setPermissionLoading] = useState(false);
  const [showPermissionGuide, setShowPermissionGuide] = useState(false);
  const [suppressPermissionGuide, setSuppressPermissionGuide] = useState(false);
  const [mouseRateHz, setMouseRateHz] = useState(125);
  const [runAsAdmin, setRunAsAdmin] = useState(false);
  const [launchOnBoot, setLaunchOnBoot] = useState(false);
  const [silentStart, setSilentStart] = useState(false);
  const [settingsBusy, setSettingsBusy] = useState(false);

  useEffect(() => {
    try {
      const savedCode = localStorage.getItem(STORAGE.pairCode);
      if (savedCode) {
        setCode(savedCode);
      }

      setSuppressPermissionGuide(loadBool(STORAGE.permissionSuppress, false));
      setRunAsAdmin(loadBool(STORAGE.runAsAdmin, false));
      setLaunchOnBoot(loadBool(STORAGE.launchOnBoot, false));
      setSilentStart(loadBool(STORAGE.silentStart, false));

      const savedRate = Number(localStorage.getItem(STORAGE.mouseRateHz));
      if (!Number.isNaN(savedRate)) {
        setMouseRateHz(Math.min(1000, Math.max(125, Math.round(savedRate))));
      }
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    void invoke<StartupSettings>("get_startup_settings")
      .then((settings) => {
        setRunAsAdmin(settings.run_as_admin);
        setLaunchOnBoot(settings.launch_on_boot);
        setSilentStart(settings.silent_start);
        try {
          localStorage.setItem(
            STORAGE.runAsAdmin,
            settings.run_as_admin ? "1" : "0"
          );
          localStorage.setItem(
            STORAGE.launchOnBoot,
            settings.launch_on_boot ? "1" : "0"
          );
          localStorage.setItem(
            STORAGE.silentStart,
            settings.silent_start ? "1" : "0"
          );
        } catch {
          // ignore
        }
      })
      .catch(() => {
        showToast({
          tone: "error",
          message: "启动设置读取失败，已使用本地缓存。",
        });
      });
  }, [showToast]);

  useEffect(() => {
    const loadPermissionStatus = async () => {
      setPermissionLoading(true);

      try {
        const status = await invoke<PermissionStatus>("check_permissions");
        setPermission(status);
      } catch {
        showToast({ tone: "error", message: "权限状态检查失败。" });
      } finally {
        setPermissionLoading(false);
      }
    };

    const acked = loadBool(STORAGE.permissionAck, false);
    if (!acked && !suppressPermissionGuide) {
      setShowPermissionGuide(true);
    }

    void loadPermissionStatus();
  }, [showToast, suppressPermissionGuide]);

  const relaunchAsAdmin = async () => {
    try {
      await invoke("relaunch_as_admin");
    } catch {
      showToast({ tone: "error", message: "管理员重启请求失败。" });
    }
  };

  useEffect(() => {
    void invoke("set_role", { role }).catch(() => {
      // ignore
    });
  }, [role]);

  useEffect(() => {
    void invoke("set_mouse_report_rate", { hz: mouseRateHz }).catch(() => {
      showToast({ tone: "error", message: "鼠标回报率设置失败。" });
    });

    try {
      localStorage.setItem(STORAGE.mouseRateHz, String(mouseRateHz));
    } catch {
      // ignore
    }
  }, [mouseRateHz, showToast]);

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) {
      showToast({ tone: "error", message: "请输入 6 位数字配对码。" });
      return;
    }

    setSettingsBusy(true);
    try {
      await invoke("set_pair_code", { code: trimmed });
      try {
        localStorage.setItem(STORAGE.pairCode, trimmed);
      } catch {
        // ignore
      }
      showToast({ tone: "success", message: "配对码已更新。" });
    } catch {
      showToast({ tone: "error", message: "配对码更新失败。" });
    } finally {
      setSettingsBusy(false);
    }
  };

  const persistBoolSetting = (key: string, value: boolean) => {
    try {
      localStorage.setItem(key, value ? "1" : "0");
    } catch {
      // ignore
    }
  };

  const applyStartupSettings = (settings: StartupSettings) => {
    setRunAsAdmin(settings.run_as_admin);
    setLaunchOnBoot(settings.launch_on_boot);
    setSilentStart(settings.silent_start);
    persistBoolSetting(STORAGE.runAsAdmin, settings.run_as_admin);
    persistBoolSetting(STORAGE.launchOnBoot, settings.launch_on_boot);
    persistBoolSetting(STORAGE.silentStart, settings.silent_start);
  };

  const toggleAdminMode = async (next: boolean) => {
    const previous = runAsAdmin;
    setRunAsAdmin(next);
    setSettingsBusy(true);
    try {
      const settings = await invoke<StartupSettings>("set_run_as_admin", {
        enabled: next,
      });
      applyStartupSettings(settings);
      showToast({
        tone: "success",
        message: next ? "已启用管理员模式启动。" : "已关闭管理员模式启动。",
      });
      if (next && !permission?.is_admin) {
        await relaunchAsAdmin();
      }
    } catch {
      setRunAsAdmin(previous);
      persistBoolSetting(STORAGE.runAsAdmin, previous);
      showToast({ tone: "error", message: "管理员模式启动设置失败。" });
      if (next && !permission?.is_admin) {
        await relaunchAsAdmin();
      }
    } finally {
      setSettingsBusy(false);
    }
  };

  const updateLaunchOnBoot = async (next: boolean) => {
    const previous = launchOnBoot;
    setLaunchOnBoot(next);
    setSettingsBusy(true);
    try {
      const settings = await invoke<StartupSettings>("set_launch_on_boot", {
        enabled: next,
      });
      applyStartupSettings(settings);
      showToast({
        tone: "success",
        message: next ? "已启用开机自启。" : "已关闭开机自启。",
      });
    } catch {
      setLaunchOnBoot(previous);
      persistBoolSetting(STORAGE.launchOnBoot, previous);
      showToast({ tone: "error", message: "开机自启设置失败。" });
    } finally {
      setSettingsBusy(false);
    }
  };

  const updateSilentStart = async (next: boolean) => {
    const previous = silentStart;
    setSilentStart(next);
    setSettingsBusy(true);
    try {
      const settings = await invoke<StartupSettings>("set_silent_start", {
        enabled: next,
      });
      applyStartupSettings(settings);
      showToast({
        tone: "success",
        message: next ? "已启用静默启动。" : "已关闭静默启动。",
      });
    } catch {
      setSilentStart(previous);
      persistBoolSetting(STORAGE.silentStart, previous);
      showToast({ tone: "error", message: "静默启动设置失败。" });
    } finally {
      setSettingsBusy(false);
    }
  };

  const closePermissionGuide = () => {
    setShowPermissionGuide(false);

    try {
      localStorage.setItem(STORAGE.permissionAck, "1");
      localStorage.setItem(
        STORAGE.permissionSuppress,
        suppressPermissionGuide ? "1" : "0"
      );
    } catch {
      // ignore
    }
  };

  return {
    code,
    setCode,
    permission,
    permissionLoading,
    showPermissionGuide,
    suppressPermissionGuide,
    setSuppressPermissionGuide,
    mouseRateHz,
    setMouseRateHz,
    runAsAdmin,
    launchOnBoot,
    silentStart,
    settingsBusy,
    submitCode,
    toggleAdminMode,
    setLaunchOnBoot: updateLaunchOnBoot,
    setSilentStart: updateSilentStart,
    closePermissionGuide,
    relaunchAsAdmin,
  };
}
