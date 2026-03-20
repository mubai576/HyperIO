import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppRole, PermissionStatus } from "../types";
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

  const toggleAdminMode = async (next: boolean) => {
    updateBoolSetting(STORAGE.runAsAdmin, next, setRunAsAdmin);
    if (next && !permission?.is_admin) {
      await relaunchAsAdmin();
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
    setLaunchOnBoot: (next: boolean) => updateBoolSetting(STORAGE.launchOnBoot, next, setLaunchOnBoot),
    setSilentStart: (next: boolean) => updateBoolSetting(STORAGE.silentStart, next, setSilentStart),
    closePermissionGuide,
    relaunchAsAdmin,
  };
}
