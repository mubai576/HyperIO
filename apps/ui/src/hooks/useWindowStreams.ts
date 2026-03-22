import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  PeerInfo,
  StreamableWindowInfo,
  WindowFrameResource,
  WindowStreamFrameSnapshot,
  WindowStreamSession,
} from "../types";

const POLL_MS = 2000;
const PREVIEW_POLL_MS = 500;

export function useWindowStreams(peers: PeerInfo[]) {
  const [windows, setWindows] = useState<StreamableWindowInfo[]>([]);
  const [sessions, setSessions] = useState<WindowStreamSession[]>([]);
  const [frameSnapshots, setFrameSnapshots] = useState<
    Record<string, WindowStreamFrameSnapshot>
  >({});
  const [frameResources, setFrameResources] = useState<
    Record<string, WindowFrameResource>
  >({});
  const frameResourcesRef = useRef<Record<string, WindowFrameResource>>({});
  const [loading, setLoading] = useState(false);

  const defaultHostPeerId =
    peers.find((peer) => peer.connected_online)?.id ??
    peers.find((peer) => peer.discovery_online)?.id ??
    "local";

  useEffect(() => {
    frameResourcesRef.current = frameResources;
  }, [frameResources]);

  useEffect(() => {
    let cancelled = false;

    const refresh = async () => {
      setLoading(true);
      try {
        const [nextWindows, nextSessions] = await Promise.all([
          invoke<StreamableWindowInfo[]>("list_streamable_windows"),
          invoke<WindowStreamSession[]>("list_window_stream_sessions"),
        ]);
        if (!cancelled) {
          setWindows(nextWindows);
          setSessions(nextSessions);
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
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

  useEffect(() => {
    let cancelled = false;

    const refreshPreviews = async () => {
      if (sessions.length === 0) {
        if (!cancelled) {
          setFrameSnapshots({});
          setFrameResources({});
        }
        return;
      }

      const nextSnapshots = await invoke<WindowStreamFrameSnapshot[]>(
        "list_window_stream_frame_snapshots",
        {
          sessionIds: sessions.map((session) => session.session_id),
        }
      );

      if (cancelled) {
        return;
      }

      setFrameSnapshots(() =>
        Object.fromEntries(
          nextSnapshots.map(
            (snapshot) => [snapshot.session_id, snapshot] as const
          )
        )
      );

      const nextResourceIds = new Set(
        nextSnapshots.map((snapshot) => snapshot.resource_id)
      );
      const missingResourceIds = nextSnapshots
        .map((snapshot) => snapshot.resource_id)
        .filter((resourceId) => !frameResourcesRef.current[resourceId]);

      if (missingResourceIds.length > 0) {
        const resources = await Promise.all(
          missingResourceIds.map((resourceId) =>
            invoke<WindowFrameResource | null>("get_window_frame_resource", {
              resourceId,
            })
          )
        );

        if (cancelled) {
          return;
        }

        setFrameResources((current) => {
          const next = Object.fromEntries(
            Object.entries(current).filter(([resourceId]) =>
              nextResourceIds.has(resourceId)
            )
          ) as Record<string, WindowFrameResource>;
          for (const resource of resources) {
            if (resource) {
              next[resource.resource_id] = resource;
            }
          }
          return next;
        });
        return;
      }

      setFrameResources(
        (current) =>
          Object.fromEntries(
            Object.entries(current).filter(([resourceId]) =>
              nextResourceIds.has(resourceId)
            )
          ) as Record<string, WindowFrameResource>
      );
    };

    void refreshPreviews();
    const id = window.setInterval(() => {
      void refreshPreviews();
    }, PREVIEW_POLL_MS);

    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [sessions]);

  const openWindowStream = async (window: StreamableWindowInfo) => {
    const session = await invoke<WindowStreamSession>("open_window_stream", {
      window,
      hostPeerId: defaultHostPeerId,
    });
    setSessions((current) => {
      const next = current.filter(
        (item) => item.window_id !== session.window_id
      );
      next.unshift(session);
      return next;
    });
    return session;
  };

  const closeWindowStream = async (sessionId: string) => {
    await invoke("close_window_stream", { sessionId });
    setSessions((current) =>
      current.filter((item) => item.session_id !== sessionId)
    );
  };

  const moveWindowStreamSurface = async (
    sessionId: string,
    x: number,
    y: number
  ) => {
    await invoke("move_window_stream_surface", { sessionId, x, y });
    setSessions((current) =>
      current.map((item) =>
        item.session_id === sessionId ? { ...item, x, y } : item
      )
    );
  };

  return {
    windows,
    sessions,
    frameSnapshots,
    frameResources,
    loading,
    openWindowStream,
    closeWindowStream,
    moveWindowStreamSurface,
  };
}
