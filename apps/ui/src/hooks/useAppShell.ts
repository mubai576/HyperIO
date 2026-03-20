import { useEffect, useState } from "react";
import type { AppMode, AppRole } from "../types";
import { loadMode, loadRole, STORAGE } from "../utils";

export function useAppShell() {
  const [role, setRole] = useState<AppRole>(() => loadRole());
  const [mode, setMode] = useState<AppMode>(() => loadMode());

  useEffect(() => {
    if (mode === "controller" || mode === "controlled") {
      setRole(mode);
    }

    try {
      localStorage.setItem(STORAGE.mode, mode);
    } catch {
      // ignore
    }
  }, [mode]);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE.role, role);
    } catch {
      // ignore
    }
  }, [role]);

  return {
    mode,
    setMode,
    role,
  };
}
