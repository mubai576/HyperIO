import { renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useWindowStreamingState } from "./useWindowStreamingState";

const invokeMock = vi.fn();
const storageGetManyMock = vi.fn();
const storageSetMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock("../storage", () => ({
  storageGetMany: (...args: unknown[]) => storageGetManyMock(...args),
  storageSet: (...args: unknown[]) => storageSetMock(...args),
}));

describe("useWindowStreamingState", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    storageGetManyMock.mockReset();
    storageSetMock.mockReset();

    storageGetManyMock.mockResolvedValue({
      "hyperio.input_mode": "remote_control",
      "hyperio.capture_provider": undefined,
      "hyperio.capture_provider_user_set": false,
    });

    invokeMock.mockImplementation((command: string) => {
      if (command === "get_capture_capabilities") {
        return Promise.resolve({
          windows_graphics_capture_supported: true,
          windows_graphics_capture_ready: true,
          windows_graphics_capture_reason: null,
          h265_encoder_supported: false,
          h265_encoder_ready: false,
          h265_encoder_reason: "test_probe",
          native_streaming_supported: false,
          native_streaming_ready: false,
          native_streaming_reason: "test_probe",
          native_playback_supported: false,
          native_playback_ready: false,
          native_playback_reason: "test_probe",
        });
      }
      if (command === "set_input_mode" || command === "set_capture_provider") {
        return Promise.resolve();
      }
      if (command === "get_virtual_cursor_state") {
        return Promise.resolve({
          x: 0,
          y: 0,
          visible: false,
          remote_active: false,
        });
      }
      return Promise.resolve();
    });
  });

  it("defaults to windows_graphics_capture on first load", async () => {
    const { result } = renderHook(() => useWindowStreamingState());

    await waitFor(() => {
      expect(result.current.captureProvider).toBe("windows_graphics_capture");
    });

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_capture_provider", {
        provider: "windows_graphics_capture",
      });
    });
  });

  it("migrates legacy metadata_only storage back to windows_graphics_capture", async () => {
    storageGetManyMock.mockResolvedValue({
      "hyperio.input_mode": "remote_control",
      "hyperio.capture_provider": "metadata_only",
      "hyperio.capture_provider_user_set": false,
    });

    const { result } = renderHook(() => useWindowStreamingState());

    await waitFor(() => {
      expect(result.current.captureProvider).toBe("windows_graphics_capture");
    });

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_capture_provider", {
        provider: "windows_graphics_capture",
      });
    });
  });

  it("keeps metadata_only only when explicitly stored", async () => {
    storageGetManyMock.mockResolvedValue({
      "hyperio.input_mode": "remote_control",
      "hyperio.capture_provider": "metadata_only",
      "hyperio.capture_provider_user_set": true,
    });

    const { result } = renderHook(() => useWindowStreamingState());

    await waitFor(() => {
      expect(result.current.captureProvider).toBe("metadata_only");
    });

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_capture_provider", {
        provider: "metadata_only",
      });
    });
  });
});
