import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { RemoteWindowStreamSurface } from "../types";

const POLL_MS = 250;

export function useRemoteWindowStreams() {
  const [surfaces, setSurfaces] = useState<RemoteWindowStreamSurface[]>([]);

  useEffect(() => {
    let cancelled = false;

    const refresh = async () => {
      try {
        const next = await invoke<RemoteWindowStreamSurface[]>(
          "list_remote_window_stream_surfaces"
        );
        if (!cancelled) {
          setSurfaces(next);
        }
      } catch {
        if (!cancelled) {
          setSurfaces([]);
        }
      }
    };

    void refresh();
    const id = window.setInterval(() => {
      void refresh();
    }, POLL_MS);

    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, []);

  return surfaces;
}
