import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import App from "./App";
import * as native from "./native";

// listen mock: stores handlers keyed by event name so tests can fire them.
const listenerMap = new Map<string, (payload: unknown) => void>();
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, handler: (e: { payload: unknown }) => void) => {
    listenerMap.set(event, (payload) => handler({ payload }));
    return Promise.resolve(() => listenerMap.delete(event));
  }),
}));

vi.mock("./native", () => ({
  getReportState: vi.fn(),
  startReport: vi.fn(),
  cancelReport: vi.fn(),
  captureScreenshot: vi.fn(),
  addItem: vi.fn(),
  saveReport: vi.fn(),
  publishWidget: vi.fn(),
  showPanel: vi.fn(),
  hidePanel: vi.fn(),
  pointerInMenu: vi.fn(),
  quitShell: vi.fn(),
}));

// Fire a widget-open event (hover = focus:false, click = focus:true).
function fireOpen(focus = false) {
  const handler = listenerMap.get("fq:widget-open");
  if (!handler) throw new Error("fq:widget-open listener not registered");
  act(() => handler(focus));
}

beforeEach(() => {
  vi.resetAllMocks();
  listenerMap.clear();
  vi.mocked(native.getReportState).mockResolvedValue({
    active: false,
    item_count: 0,
  });
  vi.mocked(native.startReport).mockResolvedValue({
    active: true,
    item_count: 0,
  });
  vi.mocked(native.publishWidget).mockResolvedValue(undefined);
  vi.mocked(native.showPanel).mockResolvedValue(undefined);
  vi.mocked(native.hidePanel).mockResolvedValue(undefined);
  vi.mocked(native.quitShell).mockResolvedValue(undefined);
  vi.mocked(native.captureScreenshot).mockResolvedValue("cropped");
  vi.mocked(native.addItem).mockResolvedValue({ active: true, item_count: 1 });
  vi.mocked(native.saveReport).mockResolvedValue(true);
  vi.mocked(native.cancelReport).mockResolvedValue(undefined);
  // pointerInMenu returns true by default so hover tracking does not close menu.
  vi.mocked(native.pointerInMenu).mockResolvedValue(true);
});
afterEach(cleanup);

async function startAndOpenMenu() {
  render(<App />);
  await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
  await waitFor(() =>
    expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
      expect.objectContaining({ ready: true }),
    ),
  );
  fireOpen(); // hover open
  fireEvent.click(
    await screen.findByRole("button", { name: /iniciar relatório/i }),
  );
  await waitFor(() =>
    expect(
      screen.queryByRole("button", { name: /iniciar relatório/i }),
    ).toBeNull(),
  );
  // Open menu again (now active report).
  fireOpen();
}

describe("widget capture", () => {
  it("retains the finished image and opens the form", async () => {
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    const preview = await screen.findByAltText("Captura");
    expect(preview.getAttribute("src")).toBe("data:image/png;base64,cropped");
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
  });

  it("cancels without saving when captureScreenshot returns null", async () => {
    vi.mocked(native.captureScreenshot).mockResolvedValue(null);
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    await waitFor(() => expect(native.hidePanel).toHaveBeenCalled());
    expect(native.addItem).not.toHaveBeenCalled();
    expect(screen.queryByAltText("Captura")).toBeNull();
  });

  it("shows a native capture failure as a notice and allows retry", async () => {
    vi.mocked(native.captureScreenshot).mockRejectedValueOnce(
      "Permissão de captura negada",
    );
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Permissão de captura negada");
    expect(native.addItem).not.toHaveBeenCalled();
    // Dismiss notice and verify Print is available via open
    fireEvent.click(
      screen.getByRole("button", { name: "Dispensar notificação" }),
    );
    await waitFor(() => expect(native.hidePanel).toHaveBeenCalled());
    fireOpen();
    expect(await screen.findByRole("button", { name: "Print" })).toBeTruthy();
  });

  it("image is preserved and form is shown; cancelling form does not save item", async () => {
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    await screen.findByAltText("Captura");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    await waitFor(() => expect(native.hidePanel).toHaveBeenCalled());
    expect(native.addItem).not.toHaveBeenCalled();
  });

  it("second Print click while busy does not start a second capture", async () => {
    let resolve: (v: string | null) => void;
    vi.mocked(native.captureScreenshot).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolve = r;
        }),
    );
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    await waitFor(() => expect(native.captureScreenshot).toHaveBeenCalled());
    const printBtn = screen.queryByRole("button", { name: "Print" });
    if (printBtn) fireEvent.click(printBtn);
    resolve!("cropped");
    await screen.findByAltText("Captura");
    expect(native.captureScreenshot).toHaveBeenCalledTimes(1);
  });
});

describe("panel show/hide", () => {
  it("initialisation failure shows error and allows retry", async () => {
    vi.mocked(native.getReportState).mockRejectedValueOnce(
      new Error("store failed"),
    );
    render(<App />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("store failed");
    vi.mocked(native.getReportState).mockResolvedValue({
      active: false,
      item_count: 0,
    });
    fireEvent.click(screen.getByRole("button", { name: "Tentar novamente" }));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
  });

  it("hover does not open the menu or call showPanel", async () => {
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    vi.mocked(native.showPanel).mockClear();
    // mouseEnter on the panel-root should not trigger any action
    const panel = document.querySelector(".panel-root");
    if (panel) fireEvent.mouseEnter(panel);
    expect(native.showPanel).not.toHaveBeenCalled();
  });

  it("Esc closes the menu without triggering capture or form", async () => {
    await startAndOpenMenu();
    expect(await screen.findByRole("button", { name: "Print" })).toBeTruthy();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Print" })).toBeNull(),
    );
    expect(native.captureScreenshot).not.toHaveBeenCalled();
  });

  it("print does not call showPanel during capture", async () => {
    let resolveCapture!: (v: string | null) => void;
    vi.mocked(native.captureScreenshot).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolveCapture = r;
        }),
    );
    await startAndOpenMenu();
    vi.mocked(native.showPanel).mockClear();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    await waitFor(() => expect(native.captureScreenshot).toHaveBeenCalled());
    expect(native.showPanel).not.toHaveBeenCalled();
    resolveCapture("cropped");
    await screen.findByAltText("Captura");
  });

  it("publishWidget receives ready:true once listener is registered", async () => {
    render(<App />);
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
  });
});

describe("widget visual states", () => {
  it("panel menu expands when open fires", async () => {
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    expect(
      await screen.findByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
    // Second hover open while menu is open — no-op, menu stays.
    fireOpen(false);
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "Iniciar relatório" }),
      ).not.toBeNull(),
    );
    // Esc closes menu.
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "Iniciar relatório" }),
      ).toBeNull(),
    );
  });

  it("renders errors using an SVG and an accessible alert instead of emoji", async () => {
    vi.mocked(native.startReport).mockRejectedValueOnce(
      "Não foi possível iniciar",
    );
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    fireEvent.click(
      await screen.findByRole("button", { name: "Iniciar relatório" }),
    );
    const alert = await screen.findByRole("alert");
    expect(alert.getAttribute("data-kind")).toBe("error");
    expect(alert.textContent).toContain("Não foi possível iniciar");
    expect(alert.querySelector("svg")).toBeTruthy();
  });
});

describe("active menu actions", () => {
  it("active menu has exactly Print, Escrever and Finalizar without Descartar", async () => {
    vi.mocked(native.getReportState).mockResolvedValue({
      active: true,
      item_count: 0,
    });
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    await screen.findByRole("button", { name: "Print" });
    expect(screen.getByRole("button", { name: "Escrever" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Finalizar" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Descartar" })).toBeNull();
  });

  it("blur on menu closes it without calling cancelReport", async () => {
    await startAndOpenMenu();
    await screen.findByRole("button", { name: "Print" });
    fireEvent.blur(window);
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Print" })).toBeNull(),
    );
    expect(native.cancelReport).not.toHaveBeenCalled();
  });

  it("blur on form preserves content and keeps form visible", async () => {
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Escrever" }));
    const titleInput = await screen.findByLabelText<HTMLInputElement>("Título");
    fireEvent.change(titleInput, { target: { value: "Meu título" } });
    fireEvent.blur(window);
    expect(titleInput.value).toBe("Meu título");
    expect(screen.getByRole("form")).toBeTruthy();
  });

  it("Esc on form cancels item without destroying report", async () => {
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Escrever" }));
    await screen.findByRole("form");
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
    expect(native.addItem).not.toHaveBeenCalled();
    await waitFor(() => expect(native.hidePanel).toHaveBeenCalled());
  });

  it("double submit calls addItem only once", async () => {
    let resolveAdd!: (v: { active: boolean; item_count: number }) => void;
    vi.mocked(native.addItem).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolveAdd = r;
        }),
    );
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Escrever" }));
    fireEvent.change(await screen.findByLabelText("Título"), {
      target: { value: "Bug" },
    });
    const saveBtn = screen.getByRole<HTMLButtonElement>("button", {
      name: "Salvar",
    });
    fireEvent.click(saveBtn);
    fireEvent.submit(screen.getByRole("form"));
    expect(native.addItem).toHaveBeenCalledTimes(1);
    resolveAdd({ active: true, item_count: 1 });
  });

  it("addItem rejection preserves form content and allows retry", async () => {
    vi.mocked(native.addItem).mockRejectedValueOnce("Disco cheio");
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Escrever" }));
    fireEvent.change(await screen.findByLabelText("Título"), {
      target: { value: "Bug" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Disco cheio");
    expect(screen.getByLabelText<HTMLInputElement>("Título").value).toBe("Bug");
    vi.mocked(native.addItem).mockResolvedValueOnce({
      active: true,
      item_count: 1,
    });
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(native.addItem).toHaveBeenCalledTimes(2));
  });

  it("addItem resolve then showPanel rejection does not re-send item", async () => {
    vi.mocked(native.addItem).mockResolvedValue({
      active: true,
      item_count: 1,
    });
    await startAndOpenMenu();
    vi.mocked(native.showPanel).mockImplementation((kind) => {
      if (kind === "success") return Promise.reject(new Error("Sem espaço"));
      return Promise.resolve();
    });
    fireEvent.click(await screen.findByRole("button", { name: "Escrever" }));
    fireEvent.change(await screen.findByLabelText("Título"), {
      target: { value: "Bug" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(native.addItem).toHaveBeenCalledTimes(1));
    expect(native.addItem).toHaveBeenCalledTimes(1);
  });

  it("capture form showPanel failure preserves the PNG", async () => {
    vi.mocked(native.showPanel).mockImplementation((kind) => {
      if (kind === "form") return Promise.reject(new Error("Sem espaço"));
      return Promise.resolve();
    });
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    const img = await screen.findByAltText("Captura");
    expect(img.getAttribute("src")).toBe("data:image/png;base64,cropped");
  });

  it("concurrent open during showPanel does not produce two showPanel calls", async () => {
    let resolvePanel!: () => void;
    vi.mocked(native.showPanel).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolvePanel = r;
        }),
    );
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    // First open starts panel show
    fireOpen();
    // Second open while busy — lock guard prevents it
    fireOpen();
    resolvePanel();
    await screen.findByRole("button", { name: "Iniciar relatório" });
    expect(native.showPanel).toHaveBeenCalledTimes(1);
  });

  it("open while menu already open (hover) does nothing", async () => {
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen(); // open menu
    await screen.findByRole("button", { name: "Iniciar relatório" });
    vi.mocked(native.showPanel).mockClear();
    // Hover open again while menu is already open — should be no-op
    fireOpen(false);
    await waitFor(() => expect(native.showPanel).not.toHaveBeenCalled());
    // Menu should still be visible
    expect(
      screen.queryByRole("button", { name: "Iniciar relatório" }),
    ).not.toBeNull();
  });

  it("open with focus=true while menu open calls showPanel to focus", async () => {
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen(false); // hover open (no focus)
    await screen.findByRole("button", { name: "Iniciar relatório" });
    vi.mocked(native.showPanel).mockClear();
    // Click open while menu already open — should request focus via showPanel
    fireOpen(true);
    await waitFor(() =>
      expect(native.showPanel).toHaveBeenCalledWith("idle_menu", true),
    );
  });

  it("open during capture (capturing view) is ignored", async () => {
    let resolveCapture!: (v: string | null) => void;
    vi.mocked(native.captureScreenshot).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolveCapture = r;
        }),
    );
    vi.mocked(native.getReportState).mockResolvedValue({
      active: true,
      item_count: 0,
    });
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen(); // open menu
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    await waitFor(() => expect(native.captureScreenshot).toHaveBeenCalled());
    vi.mocked(native.showPanel).mockClear();
    // Open while capturing — must be ignored
    fireOpen(false);
    expect(native.showPanel).not.toHaveBeenCalled();
    resolveCapture(null);
    await waitFor(() => expect(native.hidePanel).toHaveBeenCalled());
  });

  it("hover tracking pointerInMenu error is recoverable — menu stays open", async () => {
    vi.mocked(native.pointerInMenu).mockRejectedValue(new Error("IPC error"));
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    await screen.findByRole("button", { name: "Iniciar relatório" });
    // Even with IPC errors, menu should not close immediately
    await new Promise((r) => setTimeout(r, 100));
    expect(
      screen.queryByRole("button", { name: "Iniciar relatório" }),
    ).not.toBeNull();
  });
});

describe("finalize flow", () => {
  it("cancelled dialog keeps report active and count intact", async () => {
    vi.mocked(native.saveReport).mockResolvedValue(false);
    vi.mocked(native.getReportState).mockResolvedValue({
      active: true,
      item_count: 2,
    });
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
    await waitFor(() => expect(native.hidePanel).toHaveBeenCalled());
    // Report still active — open gives active menu
    fireOpen();
    expect(
      await screen.findByRole("button", { name: "Finalizar" }),
    ).toBeTruthy();
  });

  it("rejected finalize shows error and report remains active", async () => {
    vi.mocked(native.saveReport).mockRejectedValueOnce("Disco cheio");
    vi.mocked(native.getReportState).mockResolvedValue({
      active: true,
      item_count: 1,
    });
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Disco cheio");
    fireEvent.click(
      screen.getByRole("button", { name: "Dispensar notificação" }),
    );
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    fireOpen();
    expect(
      await screen.findByRole("button", { name: "Finalizar" }),
    ).toBeTruthy();
  });

  it("successful finalize sets state inactive with correct message and one saveReport call", async () => {
    vi.mocked(native.saveReport).mockResolvedValue(true);
    vi.mocked(native.getReportState).mockResolvedValue({
      active: true,
      item_count: 1,
    });
    render(<App />);
    await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
    await waitFor(() =>
      expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
        expect.objectContaining({ ready: true }),
      ),
    );
    fireOpen();
    fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Relatório ZIP salvo");
    expect(native.saveReport).toHaveBeenCalledTimes(1);
    fireEvent.click(
      screen.getByRole("button", { name: "Dispensar notificação" }),
    );
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    fireOpen();
    expect(
      await screen.findByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
  });

  it("success notice auto-dismisses after 2500ms", async () => {
    let dismissCallback: (() => void) | null = null;
    const originalSetTimeout = globalThis.setTimeout;
    vi.spyOn(globalThis, "setTimeout").mockImplementation(((
      fn: TimerHandler,
      delay?: number,
      ...args: unknown[]
    ) => {
      if (delay === 2500) {
        dismissCallback = fn as () => void;
        return 0 as unknown as ReturnType<typeof setTimeout>;
      }
      return originalSetTimeout(fn, delay, ...args);
    }) as typeof setTimeout);
    try {
      vi.mocked(native.saveReport).mockResolvedValue(true);
      vi.mocked(native.getReportState).mockResolvedValue({
        active: true,
        item_count: 1,
      });
      render(<App />);
      await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
      await waitFor(() =>
        expect(vi.mocked(native.publishWidget)).toHaveBeenCalledWith(
          expect.objectContaining({ ready: true }),
        ),
      );
      fireOpen();
      fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
      await screen.findByRole("status");
      expect(dismissCallback).not.toBeNull();
      await act(async () => {
        dismissCallback!();
      });
      await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    } finally {
      vi.restoreAllMocks();
    }
  });
});
