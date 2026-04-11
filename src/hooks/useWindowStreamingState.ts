import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { storageGetMany, storageSet } from "../storage";
import type {
  CaptureCapabilities,
  CaptureProvider,
  InputMode,
  VirtualCursorState,
} from "../types";
import { STORAGE } from "../utils";

const DEFAULT_CURSOR: VirtualCursorState = {
  x: 0,
  y: 0,
  visible: false,
  remote_active: false,
};

const POLL_MS = 33;

export function useWindowStreamingState() {
  const [inputMode, setInputModeState] = useState<InputMode>("remote_control");
  const [captureProvider, setCaptureProviderState] =
    useState<CaptureProvider>("metadata_only");
  const [captureCapabilities, setCaptureCapabilities] =
    useState<CaptureCapabilities>({
      windows_graphics_capture_supported: false,
      windows_graphics_capture_ready: false,
      windows_graphics_capture_reason: null,
    });
  const [captureProviderError, setCaptureProviderError] = useState<
    string | null
  >(null);
  const [cursor, setCursor] = useState<VirtualCursorState>(DEFAULT_CURSOR);
  const [hydrated, setHydrated] = useState(false);

  useEffect(() => {
    let cancelled = false;

    void storageGetMany({
      [STORAGE.inputMode]: "remote_control",
      [STORAGE.captureProvider]: "metadata_only",
    }).then((stored) => {
      if (cancelled) {
        return;
      }
      const nextMode =
        stored[STORAGE.inputMode] === "window_streaming"
          ? "window_streaming"
          : "remote_control";
      const nextCaptureProvider =
        stored[STORAGE.captureProvider] === "windows_graphics_capture"
          ? "windows_graphics_capture"
          : "metadata_only";
      setInputModeState(nextMode);
      setCaptureProviderState(nextCaptureProvider);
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

    void invoke("set_input_mode", { mode: inputMode });
    void storageSet(STORAGE.inputMode, inputMode);
  }, [hydrated, inputMode]);

  useEffect(() => {
    let cancelled = false;

    void invoke<CaptureCapabilities>("get_capture_capabilities")
      .then((capabilities) => {
        if (!cancelled) {
          setCaptureCapabilities(capabilities);
          if (
            (!capabilities.windows_graphics_capture_supported ||
              !capabilities.windows_graphics_capture_ready) &&
            captureProvider === "windows_graphics_capture"
          ) {
            setCaptureProviderState("metadata_only");
          }
        }
      })
      .catch(() => {
        if (!cancelled) {
          setCaptureCapabilities({
            windows_graphics_capture_supported: false,
            windows_graphics_capture_ready: false,
            windows_graphics_capture_reason: "capability_probe_failed",
          });
          setCaptureProviderState("metadata_only");
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!hydrated) {
      return;
    }

    if (
      captureProvider === "windows_graphics_capture" &&
      (!captureCapabilities.windows_graphics_capture_supported ||
        !captureCapabilities.windows_graphics_capture_ready)
    ) {
      return;
    }

    let cancelled = false;

    void invoke("set_capture_provider", { provider: captureProvider })
      .then(() => {
        if (cancelled) {
          return;
        }
        setCaptureProviderError(null);
        void storageSet(STORAGE.captureProvider, captureProvider);
      })
      .catch((error) => {
        if (cancelled) {
          return;
        }
        const reason =
          error instanceof Error ? error.message : String(error ?? "unknown");
        setCaptureProviderError(reason);
        if (captureProvider !== "metadata_only") {
          setCaptureProviderState("metadata_only");
          void storageSet(STORAGE.captureProvider, "metadata_only");
        }
      });

    return () => {
      cancelled = true;
    };
  }, [
    captureCapabilities.windows_graphics_capture_supported,
    captureCapabilities.windows_graphics_capture_ready,
    captureProvider,
    hydrated,
  ]);

  useEffect(() => {
    if (!hydrated || inputMode !== "window_streaming") {
      setCursor((current) =>
        current.visible || current.remote_active ? DEFAULT_CURSOR : current
      );
      return;
    }

    let cancelled = false;

    const refreshCursor = async () => {
      try {
        const next = await invoke<VirtualCursorState>(
          "get_virtual_cursor_state"
        );
        if (!cancelled) {
          setCursor(next);
        }
      } catch {
        if (!cancelled) {
          setCursor(DEFAULT_CURSOR);
        }
      }
    };

    void refreshCursor();
    const id = window.setInterval(() => {
      void refreshCursor();
    }, POLL_MS);

    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [hydrated, inputMode]);

  return {
    inputMode,
    setInputMode: setInputModeState,
    captureProvider,
    setCaptureProvider: setCaptureProviderState,
    captureCapabilities,
    captureProviderError,
    virtualCursor: cursor,
  };
}
