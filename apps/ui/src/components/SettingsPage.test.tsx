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
      captureProvider="metadata_only"
      setCaptureProvider={() => {}}
      captureCapabilities={{
        windows_graphics_capture_supported: false,
        windows_graphics_capture_ready: false,
        windows_graphics_capture_reason: "test",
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
});
