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

export const normalizeCaptureProvider = (value: unknown): CaptureProvider =>
  value === "metadata_only" ? "metadata_only" : "windows_graphics_capture";

export function useWindowStreamingState() {
  const [inputMode, setInputModeState] = useState<InputMode>("remote_control");
  const [captureProvider, setCaptureProviderState] = useState<CaptureProvider>(
    "windows_graphics_capture"
  );
  const [captureProviderUserSet, setCaptureProviderUserSet] = useState(false);
  const [captureCapabilities, setCaptureCapabilities] =
    useState<CaptureCapabilities>({
      windows_graphics_capture_supported: false,
      windows_graphics_capture_ready: false,
      windows_graphics_capture_reason: null,
      h265_encoder_supported: false,
      h265_encoder_ready: false,
      h265_encoder_reason: null,
      native_streaming_supported: false,
      native_streaming_ready: false,
      native_streaming_reason: null,
      native_playback_supported: false,
      native_playback_ready: false,
      native_playback_reason: null,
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
      [STORAGE.captureProvider]: "windows_graphics_capture",
      [STORAGE.captureProviderUserSet]: false,
    }).then((stored) => {
      if (cancelled) {
        return;
      }
      const nextMode =
        stored[STORAGE.inputMode] === "window_streaming"
          ? "window_streaming"
          : "remote_control";
      const storedCaptureProvider = normalizeCaptureProvider(
        stored[STORAGE.captureProvider]
      );
      const captureProviderWasUserSet = Boolean(
        stored[STORAGE.captureProviderUserSet]
      );
      const nextCaptureProvider =
        !captureProviderWasUserSet &&
        stored[STORAGE.captureProvider] === "metadata_only"
          ? "windows_graphics_capture"
          : storedCaptureProvider;
      setInputModeState(nextMode);
      setCaptureProviderState(nextCaptureProvider);
      setCaptureProviderUserSet(captureProviderWasUserSet);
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
        }
      })
      .catch(() => {
        if (!cancelled) {
          setCaptureCapabilities({
            windows_graphics_capture_supported: false,
            windows_graphics_capture_ready: false,
            windows_graphics_capture_reason: "capability_probe_failed",
            h265_encoder_supported: false,
            h265_encoder_ready: false,
            h265_encoder_reason: "capability_probe_failed",
            native_streaming_supported: false,
            native_streaming_ready: false,
            native_streaming_reason: "capability_probe_failed",
            native_playback_supported: false,
            native_playback_ready: false,
            native_playback_reason: "capability_probe_failed",
          });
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

    let cancelled = false;

    void invoke("set_capture_provider", { provider: captureProvider })
      .then(() => {
        if (cancelled) {
          return;
        }
        setCaptureProviderError(null);
        void storageSet(STORAGE.captureProvider, captureProvider);
        void storageSet(STORAGE.captureProviderUserSet, captureProviderUserSet);
      })
      .catch((error) => {
        if (cancelled) {
          return;
        }
        const reason =
          error instanceof Error ? error.message : String(error ?? "unknown");
        setCaptureProviderError(reason);
      });

    return () => {
      cancelled = true;
    };
  }, [captureProvider, captureProviderUserSet, hydrated]);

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
    setCaptureProvider: (next: CaptureProvider) => {
      setCaptureProviderUserSet(true);
      setCaptureProviderState(next);
    },
    captureCapabilities,
    captureProviderError,
    virtualCursor: cursor,
  };
}
