import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppRole, PermissionStatus, StartupSettings } from "../types";
import { loadBool, STORAGE } from "../utils";

export function useSettingsState(role: AppRole) {
  const [code, setCode] = useState("");
  const [permission, setPermission] = useState<PermissionStatus | null>(null);
  const [permissionLoading, setPermissionLoading] = useState(false);
  const [showPermissionGuide, setShowPermissionGuide] = useState(false);
  const [suppressPermissionGuide, setSuppressPermissionGuide] = useState(false);
  const [mouseRateHz, setMouseRateHz] = useState(125);
  const [runAsAdmin, setRunAsAdmin] = useState(false);
  const [launchOnBoot, setLaunchOnBoot] = useState(false);
  const [silentStart, setSilentStart] = useState(false);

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
          localStorage.setItem(STORAGE.runAsAdmin, settings.run_as_admin ? "1" : "0");
          localStorage.setItem(STORAGE.launchOnBoot, settings.launch_on_boot ? "1" : "0");
          localStorage.setItem(STORAGE.silentStart, settings.silent_start ? "1" : "0");
        } catch {
          // ignore
        }
      })
      .catch(() => {
        // ignore
      });
  }, []);

  const loadPermissionStatus = async () => {
    setPermissionLoading(true);

    try {
      const status = await invoke<PermissionStatus>("check_permissions");
      setPermission(status);
    } catch {
      // ignore
    } finally {
      setPermissionLoading(false);
    }
  };

  const relaunchAsAdmin = async () => {
    try {
      await invoke("relaunch_as_admin");
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    const acked = loadBool(STORAGE.permissionAck, false);
    if (!acked && !suppressPermissionGuide) {
      setShowPermissionGuide(true);
    }

    void loadPermissionStatus();
  }, [suppressPermissionGuide]);

  useEffect(() => {
    void invoke("set_role", { role }).catch(() => {
      // ignore
    });
  }, [role]);

  useEffect(() => {
    void invoke("set_mouse_report_rate", { hz: mouseRateHz }).catch(() => {
      // ignore
    });

    try {
      localStorage.setItem(STORAGE.mouseRateHz, String(mouseRateHz));
    } catch {
      // ignore
    }
  }, [mouseRateHz]);

  const submitCode = async () => {
    const trimmed = code.trim();
    if (!trimmed) {
      return;
    }

    await invoke("set_pair_code", { code: trimmed });

    try {
      localStorage.setItem(STORAGE.pairCode, trimmed);
    } catch {
      // ignore
    }
  };

  const updateBoolSetting = (key: string, value: boolean, setter: (next: boolean) => void) => {
    setter(value);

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
    try {
      localStorage.setItem(STORAGE.runAsAdmin, settings.run_as_admin ? "1" : "0");
      localStorage.setItem(STORAGE.launchOnBoot, settings.launch_on_boot ? "1" : "0");
      localStorage.setItem(STORAGE.silentStart, settings.silent_start ? "1" : "0");
    } catch {
      // ignore
    }
  };

  const toggleAdminMode = async (next: boolean) => {
    setRunAsAdmin(next);
    try {
      const settings = await invoke<StartupSettings>("set_run_as_admin", { enabled: next });
      applyStartupSettings(settings);
      if (next && !permission?.is_admin) {
        await relaunchAsAdmin();
      }
    } catch {
      updateBoolSetting(STORAGE.runAsAdmin, next, setRunAsAdmin);
      if (next && !permission?.is_admin) {
        await relaunchAsAdmin();
      }
    }
  };

  const updateLaunchOnBoot = async (next: boolean) => {
    setLaunchOnBoot(next);
    try {
      const settings = await invoke<StartupSettings>("set_launch_on_boot", { enabled: next });
      applyStartupSettings(settings);
    } catch {
      updateBoolSetting(STORAGE.launchOnBoot, next, setLaunchOnBoot);
    }
  };

  const updateSilentStart = async (next: boolean) => {
    setSilentStart(next);
    try {
      const settings = await invoke<StartupSettings>("set_silent_start", { enabled: next });
      applyStartupSettings(settings);
    } catch {
      updateBoolSetting(STORAGE.silentStart, next, setSilentStart);
    }
  };

  const closePermissionGuide = () => {
    setShowPermissionGuide(false);

    try {
      localStorage.setItem(STORAGE.permissionAck, "1");
      localStorage.setItem(STORAGE.permissionSuppress, suppressPermissionGuide ? "1" : "0");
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
    submitCode,
    toggleAdminMode,
    setLaunchOnBoot: updateLaunchOnBoot,
    setSilentStart: updateSilentStart,
    closePermissionGuide,
    relaunchAsAdmin,
  };
}
