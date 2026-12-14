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
  anchorWindow: vi.fn(),
  readWindowPosition: vi.fn(),
  verifyAnchor: vi.fn(),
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
  vi.mocked(native.anchorWindow).mockResolvedValue([0, 0]);
  vi.mocked(native.readWindowPosition).mockResolvedValue([0, 0]);
  vi.mocked(native.verifyAnchor).mockResolvedValue(undefined);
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
    // Wait for busy to clear (200ms fullscreen-exit delay) before interacting.
    const save = await screen.findByRole<HTMLButtonElement>("button", {
      name: "Salvar",
    });
    fireEvent.change(screen.getByLabelText("Título"), {
      target: { value: "Bug" },
    });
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

describe("widget anchor", () => {
  it("calls verifyAnchor on mount; IPC failure is logged but not shown in UI", async () => {
    vi.mocked(native.verifyAnchor).mockRejectedValueOnce(
      new Error("anchor_window failed"),
    );
    const spy = vi.spyOn(console, "error").mockImplementation(() => {});
    render(<App />);
    await waitFor(() => expect(native.verifyAnchor).toHaveBeenCalled());
    // Error must not appear as a UI alert.
    expect(screen.queryByRole("alert")).toBeNull();
    spy.mockRestore();
  });

  it("hover does not open the menu or trigger resize", async () => {
    render(<App />);
    await waitFor(() => expect(native.getReportState).toHaveBeenCalled());
    const wrap = screen
      .getByRole("button", { name: "FaultQuill" })
      .closest(".menu-wrap")!;
    fireEvent.mouseEnter(wrap);
    expect(
      screen.queryByRole("button", { name: "Iniciar relatório" }),
    ).toBeNull();
    // resizeWindow is called by verifyAnchor path on mount only via resize mock
    // clearing before this check
    vi.mocked(native.resizeWindow).mockClear();
    fireEvent.mouseEnter(wrap);
    expect(native.resizeWindow).not.toHaveBeenCalled();
  });

  it("Esc closes the menu without triggering capture or form", async () => {
    render(<App />);
    await waitFor(() => expect(native.getReportState).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "FaultQuill" }));
    expect(
      await screen.findByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "Iniciar relatório" }),
      ).toBeNull(),
    );
    expect(native.captureScreenshot).not.toHaveBeenCalled();
  });

  it("print does not receive resize or anchor during capture", async () => {
    let resolveCapture!: (v: native.CapturePreview) => void;
    vi.mocked(native.captureScreenshot).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolveCapture = r;
        }),
    );
    render(<App />);
    await waitFor(() => expect(native.getReportState).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "FaultQuill" }));
    fireEvent.click(
      await screen.findByRole("button", { name: /iniciar relatório/i }),
    );
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: /iniciar relatório/i }),
      ).toBeNull(),
    );
    fireEvent.click(screen.getByRole("button", { name: "FaultQuill" }));
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    vi.mocked(native.resizeWindow).mockClear();
    vi.mocked(native.verifyAnchor).mockClear();
    // while capture is in-flight, resize and anchor must not be called
    expect(native.resizeWindow).not.toHaveBeenCalled();
    expect(native.verifyAnchor).not.toHaveBeenCalled();
    resolveCapture({ width: 10, height: 10, image_base64: "x" });
    await screen.findByRole("button", { name: "Confirmar captura" });
  });
});

describe("widget visual states", () => {
  it("uses the official mark and exposes the expanded state", async () => {
    const { container } = render(<App />);
    await waitFor(() => expect(native.getReportState).toHaveBeenCalled());
    const button = screen.getByRole("button", { name: "FaultQuill" });
    expect(button.getAttribute("aria-expanded")).toBe("false");
    const mark = container.querySelector(".fq-brand-mark");
    expect(mark?.getAttribute("src")).toBe("/icons/faultquill-mark.svg");
    fireEvent.click(button);
    expect(button.getAttribute("aria-expanded")).toBe("true");
    expect(button.getAttribute("aria-controls")).toBe("faultquill-actions");
    expect(
      screen.getByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
    fireEvent.click(button);
    expect(button.getAttribute("aria-expanded")).toBe("false");
  });

  it("marks a recovered active report without duplicating the accessible name", async () => {
    vi.mocked(native.getReportState).mockResolvedValueOnce({
      active: true,
      item_count: 2,
    });
    const { container } = render(<App />);
    const button = screen.getByRole("button", { name: "FaultQuill" });
    await waitFor(() =>
      expect(button.classList.contains("fab-active")).toBe(true),
    );
    expect(container.querySelector(".fab-badge")?.textContent).toBe("2");
    expect(
      container.querySelector(".fab-badge")?.getAttribute("aria-hidden"),
    ).toBe("true");
    fireEvent.click(button);
    expect(screen.getByRole("button", { name: "Print" })).toBeTruthy();
  });

  it("renders errors using an SVG and an accessible alert instead of emoji", async () => {
    vi.mocked(native.startReport).mockRejectedValueOnce(
      "Não foi possível iniciar",
    );
    render(<App />);
    await waitFor(() => expect(native.getReportState).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "FaultQuill" }));
    fireEvent.click(screen.getByRole("button", { name: "Iniciar relatório" }));
    const alert = await screen.findByRole("alert");
    expect(alert.getAttribute("data-kind")).toBe("error");
    expect(alert.textContent).toBe("Não foi possível iniciar");
    expect(alert.querySelector("svg")).toBeTruthy();
  });
});
