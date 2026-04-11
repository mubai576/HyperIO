import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { LogViewerModal } from "./LogViewerModal";

function LogViewerModalHarness() {
  const [filterText, setFilterText] = useState("");
  const [autoRefresh, setAutoRefresh] = useState(true);

  return (
    <LogViewerModal
      content="line 1"
      loading={false}
      autoRefresh={autoRefresh}
      filterText={filterText}
      onFilterChange={setFilterText}
      onToggleAutoRefresh={setAutoRefresh}
      onRefresh={() => {}}
      onClear={() => {}}
      onCopy={() => {}}
      onOpenFile={() => {}}
      onClose={() => {}}
    />
  );
}

describe("LogViewerModal", () => {
  it("updates filter text and toggles auto refresh", async () => {
    const user = userEvent.setup();

    render(<LogViewerModalHarness />);

    const input = screen.getByPlaceholderText("筛选关键词");
    await user.type(input, "error");
    expect(input).toHaveValue("error");

    const checkbox = screen.getByRole("checkbox");
    expect(checkbox).toBeChecked();

    await user.click(checkbox);
    expect(checkbox).not.toBeChecked();
  });
});
