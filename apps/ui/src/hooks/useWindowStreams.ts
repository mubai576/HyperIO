import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  PeerInfo,
  StreamableWindowInfo,
  WindowStreamPreview,
  WindowStreamSession,
} from "../types";

const POLL_MS = 2000;
const PREVIEW_POLL_MS = 500;

export function useWindowStreams(peers: PeerInfo[]) {
  const [windows, setWindows] = useState<StreamableWindowInfo[]>([]);
  const [sessions, setSessions] = useState<WindowStreamSession[]>([]);
  const [previews, setPreviews] = useState<Record<string, WindowStreamPreview>>(
    {}
  );
  const [loading, setLoading] = useState(false);

  const defaultHostPeerId =
    peers.find((peer) => peer.connected_online)?.id ??
    peers.find((peer) => peer.discovery_online)?.id ??
    "local";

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
          setPreviews({});
        }
        return;
      }

      const nextEntries = await Promise.all(
        sessions.map(async (session) => {
          const preview = await invoke<WindowStreamPreview | null>(
            "get_window_stream_preview",
            {
              sessionId: session.session_id,
            }
          );
          return [session.session_id, preview] as const;
        })
      );

      if (cancelled) {
        return;
      }

      setPreviews(() =>
        Object.fromEntries(
          nextEntries.filter(
            (entry): entry is [string, WindowStreamPreview] => entry[1] !== null
          )
        )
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
    previews,
    loading,
    openWindowStream,
    closeWindowStream,
    moveWindowStreamSurface,
  };
}
