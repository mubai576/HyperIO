import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useToast } from "../components/ToastProvider";
import { storageGetMany, storageSet } from "../storage";
import type { AppRole, PermissionStatus, StartupSettings } from "../types";
import { STORAGE } from "../utils";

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
  const [preferencesHydrated, setPreferencesHydrated] = useState(false);

  useEffect(() => {
    let cancelled = false;

    void storageGetMany({
      [STORAGE.pairCode]: "",
      [STORAGE.permissionAck]: false,
      [STORAGE.permissionSuppress]: false,
      [STORAGE.mouseRateHz]: 125,
      [STORAGE.runAsAdmin]: false,
      [STORAGE.launchOnBoot]: false,
      [STORAGE.silentStart]: false,
    }).then((stored) => {
      if (cancelled) {
        return;
      }

      setCode(
        typeof stored[STORAGE.pairCode] === "string"
          ? stored[STORAGE.pairCode]
          : ""
      );
      setSuppressPermissionGuide(Boolean(stored[STORAGE.permissionSuppress]));
      setRunAsAdmin(Boolean(stored[STORAGE.runAsAdmin]));
      setLaunchOnBoot(Boolean(stored[STORAGE.launchOnBoot]));
      setSilentStart(Boolean(stored[STORAGE.silentStart]));

      const savedRate = Number(stored[STORAGE.mouseRateHz]);
      if (!Number.isNaN(savedRate)) {
        setMouseRateHz(Math.min(1000, Math.max(125, Math.round(savedRate))));
      }

      if (
        !stored[STORAGE.permissionAck] &&
        !stored[STORAGE.permissionSuppress]
      ) {
        setShowPermissionGuide(true);
      }

      setPreferencesHydrated(true);
    });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    void invoke<StartupSettings>("get_startup_settings")
      .then((settings) => {
        setRunAsAdmin(settings.run_as_admin);
        setLaunchOnBoot(settings.launch_on_boot);
        setSilentStart(settings.silent_start);
        void storageSet(STORAGE.runAsAdmin, settings.run_as_admin);
        void storageSet(STORAGE.launchOnBoot, settings.launch_on_boot);
        void storageSet(STORAGE.silentStart, settings.silent_start);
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

    void loadPermissionStatus();
  }, [showToast]);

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
    if (!preferencesHydrated) {
      return;
    }

    void invoke("set_mouse_report_rate", { hz: mouseRateHz }).catch(() => {
      showToast({ tone: "error", message: "鼠标回报率设置失败。" });
    });

    void storageSet(STORAGE.mouseRateHz, mouseRateHz);
  }, [mouseRateHz, preferencesHydrated, showToast]);

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) {
      showToast({ tone: "error", message: "请输入 6 位数字配对码。" });
      return;
    }

    setSettingsBusy(true);
    try {
      await invoke("set_pair_code", { code: trimmed });
      void storageSet(STORAGE.pairCode, trimmed);
      showToast({ tone: "success", message: "配对码已更新。" });
    } catch {
      showToast({ tone: "error", message: "配对码更新失败。" });
    } finally {
      setSettingsBusy(false);
    }
  };

  const persistBoolSetting = (key: string, value: boolean) => {
    void storageSet(key, value);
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
    void storageSet(STORAGE.permissionAck, true);
    void storageSet(STORAGE.permissionSuppress, suppressPermissionGuide);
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
