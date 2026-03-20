import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { PeerInfo, RecentPeer } from "../types";
import { isPendingPeer, STORAGE } from "../utils";

const RECENT_LIMIT = 8;
const CONTROLLED_HISTORY_LIMIT = 6;

const loadJson = <T>(key: string, fallback: T): T => {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
};

export function usePeerState() {
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [recents, setRecents] = useState<RecentPeer[]>(() =>
    loadJson(STORAGE.recents, [] as RecentPeer[])
  );
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>(() =>
    loadJson(STORAGE.collapsed, {} as Record<string, boolean>)
  );
  const peersRef = useRef(peers);

  useEffect(() => {
    peersRef.current = peers;
  }, [peers]);

  useEffect(() => {
    let cancelled = false;

    const tick = async () => {
      try {
        const list = await invoke<PeerInfo[]>("list_peers");
        if (cancelled) {
          return;
        }

        setPeers(list);
        localStorage.setItem(STORAGE.peersCache, JSON.stringify(list));
      } catch {
        if (cancelled || peersRef.current.length !== 0) {
          return;
        }

        try {
          const cached = localStorage.getItem(STORAGE.peersCache);
          if (cached) {
            setPeers(JSON.parse(cached) as PeerInfo[]);
          }
        } catch {
          // ignore
        }
      }
    };

    void tick();
    const id = window.setInterval(() => {
      void tick();
    }, 1000);

    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, []);

  const totalOnline = useMemo(
    () => peers.filter((peer) => peer.connected_online).length,
    [peers]
  );
  const pendingPeers = useMemo(
    () => peers.filter((peer) => isPendingPeer(peer) && peer.connected_online),
    [peers]
  );
  const discoveredPeers = useMemo(
    () =>
      peers.filter(
        (peer) => peer.state === "discovered" && peer.discovery_online
      ),
    [peers]
  );
  const mismatchPeers = useMemo(
    () => peers.filter((peer) => peer.last_error === "fingerprint mismatch"),
    [peers]
  );
  const controlledHistory = useMemo(
    () => recents.slice(0, CONTROLLED_HISTORY_LIMIT),
    [recents]
  );

  const recordRecent = (peerId: string) => {
    const peer = peersRef.current.find((item) => item.id === peerId);
    if (!peer) {
      return;
    }

    setRecents((current) => {
      const next = [
        { id: peer.id, name: peer.name, addr: peer.addr, lastSeen: Date.now() },
        ...current.filter((item) => item.id !== peer.id),
      ].slice(0, RECENT_LIMIT);

      try {
        localStorage.setItem(STORAGE.recents, JSON.stringify(next));
      } catch {
        // ignore
      }

      return next;
    });
  };

  const connectPeer = async (peerId: string) => {
    await invoke("connect_peer", { peerId });
    recordRecent(peerId);
  };

  const disconnectPeer = async (peerId: string) => {
    await invoke("disconnect_peer", { peerId });
  };

  const allowPeer = async (peerId: string) => {
    await invoke("allow_peer", { peerId });
    recordRecent(peerId);
  };

  const denyPeer = async (peerId: string) => {
    await invoke("deny_peer", { peerId });
  };

  const removePeer = async (peerId: string) => {
    await invoke("remove_peer", { peerId });
    setRecents((current) => {
      const next = current.filter((peer) => peer.id !== peerId);

      try {
        localStorage.setItem(STORAGE.recents, JSON.stringify(next));
      } catch {
        // ignore
      }

      return next;
    });

    setCollapsed((current) => {
      const next = { ...current };
      delete next[peerId];

      try {
        localStorage.setItem(STORAGE.collapsed, JSON.stringify(next));
      } catch {
        // ignore
      }

      return next;
    });
  };

  const clearRecents = () => {
    setRecents([]);

    try {
      localStorage.removeItem(STORAGE.recents);
    } catch {
      // ignore
    }
  };

  const toggleCollapsed = (peerId: string) => {
    setCollapsed((current) => {
      const next = { ...current, [peerId]: !current[peerId] };

      try {
        localStorage.setItem(STORAGE.collapsed, JSON.stringify(next));
      } catch {
        // ignore
      }

      return next;
    });
  };

  return {
    peers,
    recents,
    collapsed,
    totalOnline,
    pendingPeers,
    discoveredPeers,
    mismatchPeers,
    controlledHistory,
    connectPeer,
    disconnectPeer,
    allowPeer,
    denyPeer,
    removePeer,
    clearRecents,
    toggleCollapsed,
  };
}
