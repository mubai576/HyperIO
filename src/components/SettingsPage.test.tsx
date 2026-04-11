import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { SettingsPage } from "./SettingsPage";

function SettingsPageHarness() {
  const [code, setCode] = useState("");

  return (
    <SettingsPage
      permission={{ platform: "windows", is_admin: false, clipboard_ok: true }}
      code={code}
      setCode={setCode}
      submitCode={() => {}}
      runAsAdmin={false}
      toggleAdminMode={async () => {}}
      launchOnBoot={false}
      setLaunchOnBoot={async () => {}}
      silentStart={false}
      setSilentStart={async () => {}}
      mouseRateHz={125}
      setMouseRateHz={() => {}}
      inputMode="remote_control"
      setInputMode={() => {}}
      captureProvider="windows_graphics_capture"
      setCaptureProvider={() => {}}
      captureCapabilities={{
        windows_graphics_capture_supported: false,
        windows_graphics_capture_ready: false,
        windows_graphics_capture_reason: "test",
        h265_encoder_supported: false,
        h265_encoder_ready: false,
        h265_encoder_reason: "test",
        native_streaming_supported: false,
        native_streaming_ready: false,
        native_streaming_reason: "test",
        native_playback_supported: false,
        native_playback_ready: false,
        native_playback_reason: "test",
      }}
      captureProviderError={null}
      settingsBusy={false}
    />
  );
}

function SettingsPageReadyHarness() {
  const [captureProvider, setCaptureProvider] = useState<
    "metadata_only" | "windows_graphics_capture"
  >("windows_graphics_capture");

  return (
    <SettingsPage
      permission={{ platform: "windows", is_admin: false, clipboard_ok: true }}
      code=""
      setCode={() => {}}
      submitCode={() => {}}
      runAsAdmin={false}
      toggleAdminMode={async () => {}}
      launchOnBoot={false}
      setLaunchOnBoot={async () => {}}
      silentStart={false}
      setSilentStart={async () => {}}
      mouseRateHz={125}
      setMouseRateHz={() => {}}
      inputMode="remote_control"
      setInputMode={() => {}}
      captureProvider={captureProvider}
      setCaptureProvider={setCaptureProvider}
      captureCapabilities={{
        windows_graphics_capture_supported: true,
        windows_graphics_capture_ready: true,
        windows_graphics_capture_reason: null,
        h265_encoder_supported: false,
        h265_encoder_ready: false,
        h265_encoder_reason: "test",
        native_streaming_supported: false,
        native_streaming_ready: false,
        native_streaming_reason: "test",
        native_playback_supported: false,
        native_playback_ready: false,
        native_playback_reason: "test",
      }}
      captureProviderError={null}
      settingsBusy={false}
    />
  );
}

describe("SettingsPage", () => {
  it("filters pair code input to digits only", async () => {
    const user = userEvent.setup();

    render(<SettingsPageHarness />);

    const input = screen.getByPlaceholderText("输入 6 位数字");
    await user.type(input, "12ab34");

    expect(input).toHaveValue("1234");
  });

  it("allows selecting WGC when capabilities report ready", async () => {
    const user = userEvent.setup();

    render(<SettingsPageReadyHarness />);

    const select = screen.getByRole("combobox");
    await user.selectOptions(select, "windows_graphics_capture");

    expect(select).toHaveValue("windows_graphics_capture");
    expect(screen.getByText("WGC ready")).toBeInTheDocument();
  });

  it("shows GDI fallback as the default path when WGC is unavailable", () => {
    render(<SettingsPageHarness />);

    expect(screen.getByText("默认链路：GDI fallback")).toBeInTheDocument();
  });
});
