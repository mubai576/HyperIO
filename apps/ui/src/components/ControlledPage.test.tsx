import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import { ControlledPage } from "./ControlledPage";
import { ToastProvider } from "./ToastProvider";
import type { PeerInfo, RecentPeer } from "../types";

function renderWithToast(ui: ReactNode) {
  return render(<ToastProvider>{ui}</ToastProvider>);
}

function createPeer(overrides: Partial<PeerInfo> = {}): PeerInfo {
  return {
    id: "peer-1",
    name: "DESKTOP-ALPHA",
    addr: "192.168.0.105:38601",
    state: "pending",
    caps: 3,
    connected_online: true,
    discovery_online: true,
    last_error: null,
    pending_since_ms: 1,
    retry_count: 0,
    retry_enabled: false,
    user_initiated: false,
    screen_w: 1920,
    screen_h: 1080,
    ...overrides,
  };
}

function createRecent(overrides: Partial<RecentPeer> = {}): RecentPeer {
  return {
    id: "recent-1",
    name: "WORK-LAPTOP",
    addr: "192.168.0.200:45000",
    lastSeen: new Date("2026-03-21T12:56:00").getTime(),
    ...overrides,
  };
}

describe("ControlledPage", () => {
  it("renders empty state when there is no request, connection, or history", () => {
    renderWithToast(
      <ControlledPage
        pendingPeers={[]}
        connectedPeers={[]}
        controlledHistory={[]}
        remoteWindowStreams={[]}
        allowPeer={async () => {}}
        denyPeer={async () => {}}
        disconnectPeer={async () => {}}
        removeRecent={() => {}}
      />
    );

    expect(
      screen.getByText("当前没有等待处理的控制请求。")
    ).toBeInTheDocument();
    expect(screen.getByText("暂无历史记录。")).toBeInTheDocument();
  });

  it("renders pending request state and handles allow action", async () => {
    const user = userEvent.setup();
    const allowPeer = vi.fn(async () => {});

    renderWithToast(
      <ControlledPage
        pendingPeers={[createPeer()]}
        connectedPeers={[]}
        controlledHistory={[]}
        remoteWindowStreams={[]}
        allowPeer={allowPeer}
        denyPeer={async () => {}}
        disconnectPeer={async () => {}}
        removeRecent={() => {}}
      />
    );

    expect(
      screen.getByText("DESKTOP-ALPHA 请求控制此设备")
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "允许" }));

    expect(allowPeer).toHaveBeenCalledWith("peer-1");
  });

  it("renders connected state and allows disconnecting", async () => {
    const user = userEvent.setup();
    const disconnectPeer = vi.fn(async () => {});

    renderWithToast(
      <ControlledPage
        pendingPeers={[]}
        connectedPeers={[
          createPeer({
            id: "peer-2",
            name: "STUDIO-MINI",
            state: "approved",
            pending_since_ms: null,
            retry_enabled: false,
          }),
        ]}
        controlledHistory={[]}
        remoteWindowStreams={[]}
        allowPeer={async () => {}}
        denyPeer={async () => {}}
        disconnectPeer={disconnectPeer}
        removeRecent={() => {}}
      />
    );

    expect(
      screen.getByText("STUDIO-MINI 正在连接当前设备")
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "终止连接" }));

    expect(disconnectPeer).toHaveBeenCalledWith("peer-2");
  });

  it("renders paged history and opens history detail modal", async () => {
    const user = userEvent.setup();
    const records = [
      createRecent({ id: "recent-1", name: "A" }),
      createRecent({ id: "recent-2", name: "B" }),
      createRecent({ id: "recent-3", name: "C" }),
      createRecent({ id: "recent-4", name: "D" }),
      createRecent({ id: "recent-5", name: "E" }),
    ];

    renderWithToast(
      <ControlledPage
        pendingPeers={[]}
        connectedPeers={[]}
        controlledHistory={records}
        remoteWindowStreams={[]}
        allowPeer={async () => {}}
        denyPeer={async () => {}}
        disconnectPeer={async () => {}}
        removeRecent={() => {}}
      />
    );

    expect(screen.getByText("1 / 2")).toBeInTheDocument();
    expect(screen.getAllByText("A")[0]).toBeInTheDocument();
    expect(screen.queryByText("E")).not.toBeInTheDocument();

    await user.click(
      screen.getAllByRole("button", { name: "历史连接记录" })[0]
    );

    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByText("设备名称：")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "下一页" }));

    expect(screen.getByText("2 / 2")).toBeInTheDocument();
    expect(screen.getByText("E")).toBeInTheDocument();
  });
});
