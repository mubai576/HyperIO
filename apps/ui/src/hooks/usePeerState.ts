import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { storageGetMany, storageRemove, storageSet } from "../storage";
import type { PeerInfo, RecentPeer } from "../types";
import { isPendingPeer, STORAGE } from "../utils";

const RECENT_LIMIT = 8;
const CONTROLLED_HISTORY_LIMIT = 6;

export function usePeerState() {
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [recents, setRecents] = useState<RecentPeer[]>([]);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const peersRef = useRef(peers);
  const cachedPeersRef = useRef<PeerInfo[]>([]);

  useEffect(() => {
    peersRef.current = peers;
  }, [peers]);

  useEffect(() => {
    let cancelled = false;

    void storageGetMany({
      [STORAGE.recents]: [],
      [STORAGE.collapsed]: {},
      [STORAGE.peersCache]: [],
    }).then((stored) => {
      if (cancelled) {
        return;
      }

      setRecents(
        Array.isArray(stored[STORAGE.recents]) ? stored[STORAGE.recents] : []
      );
      setCollapsed(
        stored[STORAGE.collapsed] &&
          typeof stored[STORAGE.collapsed] === "object" &&
          !Array.isArray(stored[STORAGE.collapsed])
          ? (stored[STORAGE.collapsed] as Record<string, boolean>)
          : {}
      );
      cachedPeersRef.current = Array.isArray(stored[STORAGE.peersCache])
        ? (stored[STORAGE.peersCache] as PeerInfo[])
        : [];
    });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    let cancelled = false;

    const tick = async () => {
      try {
        const list = await invoke<PeerInfo[]>("list_peers");
        if (cancelled) {
          return;
        }

        setPeers(list);
        cachedPeersRef.current = list;
        void storageSet(STORAGE.peersCache, list);
      } catch {
        if (cancelled || peersRef.current.length !== 0) {
          return;
        }

        if (cachedPeersRef.current.length > 0) {
          setPeers(cachedPeersRef.current);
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
  const connectedPeers = useMemo(
    () => peers.filter((peer) => peer.connected_online && !isPendingPeer(peer)),
    [peers]
  );
  const controlledHistory = useMemo(
    () => recents.slice(0, CONTROLLED_HISTORY_LIMIT),
    [recents]
  );

  useEffect(() => {
    if (connectedPeers.length === 0) {
      return;
    }

    setRecents((current) => {
      const missingPeers = connectedPeers.filter(
        (peer) => !current.some((item) => item.id === peer.id)
      );

      if (missingPeers.length === 0) {
        return current;
      }

      const next = [
        ...missingPeers.map((peer) => ({
          id: peer.id,
          name: peer.name,
          addr: peer.addr,
          lastSeen: Date.now(),
        })),
        ...current,
      ].slice(0, RECENT_LIMIT);

      void storageSet(STORAGE.recents, next);
      return next;
    });
  }, [connectedPeers]);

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

      void storageSet(STORAGE.recents, next);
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
      void storageSet(STORAGE.recents, next);
      return next;
    });

    setCollapsed((current) => {
      const next = { ...current };
      delete next[peerId];
      void storageSet(STORAGE.collapsed, next);
      return next;
    });
  };

  const clearRecents = () => {
    setRecents([]);
    void storageRemove(STORAGE.recents);
  };

  const removeRecent = (peerId: string) => {
    setRecents((current) => {
      const next = current.filter((peer) => peer.id !== peerId);
      void storageSet(STORAGE.recents, next);
      return next;
    });
  };

  const toggleCollapsed = (peerId: string) => {
    setCollapsed((current) => {
      const next = { ...current, [peerId]: !current[peerId] };
      void storageSet(STORAGE.collapsed, next);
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
    connectedPeers,
    controlledHistory,
    connectPeer,
    disconnectPeer,
    allowPeer,
    denyPeer,
    removePeer,
    clearRecents,
    removeRecent,
    toggleCollapsed,
  };
}
