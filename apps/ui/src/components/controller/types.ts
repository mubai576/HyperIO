import type { PeerInfo, RecentPeer } from "../../types";

export type ControllerPageProps = {
  pendingPeers: PeerInfo[];
  discoveredPeers: PeerInfo[];
  mismatchPeers: PeerInfo[];
  clearTrust: (peerId: string) => void;
  recents: RecentPeer[];
  peers: PeerInfo[];
  clearRecents: () => void;
  connectPeer: (peerId: string) => void;
  filteredPeers: PeerInfo[];
  collapsed: Record<string, boolean>;
  toggleCollapsed: (peerId: string) => void;
  disconnectPeer: (peerId: string) => void;
  removePeer: (peerId: string) => void;
};

export type ScreenSize = { width: number; height: number };
export type ScreenPosition = { x: number; y: number };
export type ViewportOffset = { x: number; y: number };
export type SnapDetails = {
  anchorId: string;
  side: "left" | "right" | "top" | "bottom";
  distance: number;
};
