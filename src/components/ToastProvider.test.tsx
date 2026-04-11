import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ToastProvider, useToast } from "./ToastProvider";

function Demo() {
  const { showToast } = useToast();
  return (
    <button
      type="button"
      onClick={() =>
        showToast({
          tone: "success",
          message: "保存成功",
          durationMs: 5000,
        })
      }
    >
      触发
    </button>
  );
}

describe("ToastProvider", () => {
  it("renders a global toast after calling showToast", async () => {
    const user = userEvent.setup();

    render(
      <ToastProvider>
        <Demo />
      </ToastProvider>
    );

    await user.click(screen.getByRole("button", { name: "触发" }));

    expect(screen.getByText("保存成功")).toBeInTheDocument();
  });
});
