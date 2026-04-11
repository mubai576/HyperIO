import { useEffect, useState } from "react";
import { storageGetMany, storageSet } from "../storage";
import type { AppMode, AppRole } from "../types";
import { STORAGE } from "../utils";

export function useAppShell() {
  const [role, setRole] = useState<AppRole>("controller");
  const [mode, setMode] = useState<AppMode>("controller");
  const [hydrated, setHydrated] = useState(false);

  useEffect(() => {
    let cancelled = false;

    void storageGetMany({
      [STORAGE.role]: "controller",
      [STORAGE.mode]: "controller",
    }).then((stored) => {
      if (cancelled) {
        return;
      }

      const nextRole =
        stored[STORAGE.role] === "controller" ||
        stored[STORAGE.role] === "controlled"
          ? stored[STORAGE.role]
          : "controller";
      const nextMode =
        stored[STORAGE.mode] === "controller" ||
        stored[STORAGE.mode] === "controlled" ||
        stored[STORAGE.mode] === "settings"
          ? stored[STORAGE.mode]
          : "controller";

      setRole(nextRole as AppRole);
      setMode(nextMode as AppMode);
      setHydrated(true);
    });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!hydrated) {
      return;
    }

    if (mode === "controller" || mode === "controlled") {
      setRole(mode);
    }

    void storageSet(STORAGE.mode, mode);
  }, [hydrated, mode]);

  useEffect(() => {
    if (!hydrated) {
      return;
    }

    void storageSet(STORAGE.role, role);
  }, [hydrated, role]);

  return {
    mode,
    setMode,
    role,
  };
}
