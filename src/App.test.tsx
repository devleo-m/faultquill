import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import App from "./App";
import * as native from "./native";

vi.mock("./native", () => ({
  getReportState: vi.fn(),
  startReport: vi.fn(),
  cancelReport: vi.fn(),
  captureScreenshot: vi.fn(),
  finishCapture: vi.fn(),
  discardCapture: vi.fn(),
  addItem: vi.fn(),
  saveReport: vi.fn(),
  resizeWindow: vi.fn(),
  setCaptureFullscreen: vi.fn(),
  destroyWindow: vi.fn(),
}));
vi.mock("./CaptureEditor", () => ({
  default: ({
    onConfirm,
    onCancel,
    error,
  }: {
    onConfirm: (crop: native.Rect, marks: native.Rect[]) => void;
    onCancel: () => void;
    error: string | null;
  }) => (
    <>
      {error && <p role="alert">{error}</p>}
      <button
        onClick={() => onConfirm({ x: 0, y: 0, width: 10, height: 10 }, [])}
      >
        Confirmar captura
      </button>
      <button onClick={onCancel}>Cancelar captura</button>
    </>
  ),
}));

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(native.getReportState).mockResolvedValue({
    active: false,
    item_count: 0,
  });
  vi.mocked(native.startReport).mockResolvedValue({
    active: true,
    item_count: 0,
  });
  vi.mocked(native.resizeWindow).mockResolvedValue(undefined);
  vi.mocked(native.setCaptureFullscreen).mockResolvedValue(undefined);
  vi.mocked(native.discardCapture).mockResolvedValue(undefined);
  vi.mocked(native.captureScreenshot).mockResolvedValue({
    width: 20,
    height: 20,
    image_base64: "original",
  });
  vi.mocked(native.finishCapture).mockResolvedValue("cropped");
  vi.mocked(native.addItem).mockResolvedValue({ active: true, item_count: 1 });
});
afterEach(cleanup);

async function startAndCapture() {
  render(<App />);
  await waitFor(() => expect(native.getReportState).toHaveBeenCalled());
  fireEvent.click(screen.getByRole("button", { name: /faultquill/i }));
  fireEvent.click(
    await screen.findByRole("button", { name: /iniciar relatório/i }),
  );
  await waitFor(() =>
    expect(
      screen.queryByRole("button", { name: /iniciar relatório/i }),
    ).toBeNull(),
  );
  fireEvent.click(screen.getByRole("button", { name: /faultquill/i }));
  fireEvent.click(await screen.findByRole("button", { name: "Print" }));
}

describe("widget capture", () => {
  it("retains the finished image and saves it with the text", async () => {
    await startAndCapture();
    fireEvent.click(
      await screen.findByRole("button", { name: "Confirmar captura" }),
    );
    const preview = await screen.findByAltText("Captura");
    expect(preview.getAttribute("src")).toBe("data:image/png;base64,cropped");
    fireEvent.change(screen.getByLabelText("Título"), {
      target: { value: "Bug" },
    });
    const save = screen.getByRole<HTMLButtonElement>("button", {
      name: "Salvar",
    });
    await waitFor(() => expect(save.disabled).toBe(false));
    fireEvent.click(save);
    await waitFor(() =>
      expect(native.addItem).toHaveBeenCalledWith("Bug", "", "cropped"),
    );
    expect(native.setCaptureFullscreen).toHaveBeenCalledWith(false);
  });
  it("cancels without saving an item", async () => {
    await startAndCapture();
    fireEvent.click(
      await screen.findByRole("button", { name: "Cancelar captura" }),
    );
    await waitFor(() => expect(native.discardCapture).toHaveBeenCalled());
    expect(
      await screen.findByRole("button", { name: /faultquill/i }),
    ).toBeTruthy();
    expect(native.addItem).not.toHaveBeenCalled();
    expect(native.finishCapture).not.toHaveBeenCalled();
  });
  it("shows a native capture failure and allows retry", async () => {
    vi.mocked(native.captureScreenshot).mockRejectedValueOnce(
      "Permissão de captura negada",
    );
    await startAndCapture();
    expect(await screen.findByText("Permissão de captura negada")).toBeTruthy();
    expect(native.addItem).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Print" })).toBeTruthy();
  });
  it("finish failure shows error in editor and cancel recovers to widget", async () => {
    vi.mocked(native.finishCapture).mockRejectedValueOnce("Geometria inválida");
    await startAndCapture();
    fireEvent.click(
      await screen.findByRole("button", { name: "Confirmar captura" }),
    );
    expect(await screen.findByText("Geometria inválida")).toBeTruthy();
    expect(native.addItem).not.toHaveBeenCalled();
    // Editor still visible — user can cancel to recover
    fireEvent.click(screen.getByRole("button", { name: "Cancelar captura" }));
    await waitFor(() => expect(native.discardCapture).toHaveBeenCalled());
    expect(
      await screen.findByRole("button", { name: /faultquill/i }),
    ).toBeTruthy();
    expect(native.setCaptureFullscreen).toHaveBeenCalledWith(false);
  });
  it("second Print click while busy does not start a second capture", async () => {
    let resolve: (v: native.CapturePreview) => void;
    vi.mocked(native.captureScreenshot).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolve = r;
        }),
    );
    await startAndCapture();
    // FAB is disabled while capturing — a second click must not trigger another invoke
    const fab = screen.getByRole("button", { name: /faultquill/i });
    fireEvent.click(fab);
    fireEvent.click(fab);
    resolve!({ width: 10, height: 10, image_base64: "x" });
    await screen.findByRole("button", { name: "Confirmar captura" });
    expect(native.captureScreenshot).toHaveBeenCalledTimes(1);
  });
});
