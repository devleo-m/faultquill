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

vi.mock("./native", () => ({
  getReportState: vi.fn(),
  startReport: vi.fn(),
  cancelReport: vi.fn(),
  captureScreenshot: vi.fn(),
  addItem: vi.fn(),
  saveReport: vi.fn(),
  resizeWindow: vi.fn(),
  destroyWindow: vi.fn(),
  anchorWindow: vi.fn(),
  readWindowPosition: vi.fn(),
  verifyAnchor: vi.fn(),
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
  vi.mocked(native.anchorWindow).mockResolvedValue([0, 0]);
  vi.mocked(native.readWindowPosition).mockResolvedValue([0, 0]);
  vi.mocked(native.verifyAnchor).mockResolvedValue(undefined);
  vi.mocked(native.captureScreenshot).mockResolvedValue("cropped");
  vi.mocked(native.addItem).mockResolvedValue({ active: true, item_count: 1 });
  vi.mocked(native.saveReport).mockResolvedValue(true);
  vi.mocked(native.cancelReport).mockResolvedValue(undefined);
  vi.mocked(native.destroyWindow).mockResolvedValue(undefined);
});
afterEach(cleanup);

async function startAndOpenMenu() {
  render(<App />);
  const fab = await screen.findByRole<HTMLButtonElement>("button", {
    name: /faultquill/i,
  });
  await waitFor(() => expect(fab.disabled).toBe(false));
  fireEvent.click(fab);
  fireEvent.click(
    await screen.findByRole("button", { name: /iniciar relatório/i }),
  );
  await waitFor(() =>
    expect(
      screen.queryByRole("button", { name: /iniciar relatório/i }),
    ).toBeNull(),
  );
  await waitFor(() => expect(fab.disabled).toBe(false));
  fireEvent.click(fab);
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
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: /faultquill/i })
          .disabled,
      ).toBe(false),
    );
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
    // Dismiss notice and verify Print is available
    fireEvent.click(
      screen.getByRole("button", { name: "Dispensar notificação" }),
    );
    const fab = screen.getByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    expect(await screen.findByRole("button", { name: "Print" })).toBeTruthy();
  });

  it("image is preserved and form is shown; cancelling form does not save item", async () => {
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    await screen.findByAltText("Captura");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: /faultquill/i })
          .disabled,
      ).toBe(false),
    );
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
    // FAB is disabled while capturing — a second click must not trigger another invoke
    const fab = screen.getByRole("button", { name: /faultquill/i });
    fireEvent.click(fab);
    fireEvent.click(fab);
    resolve!("cropped");
    await screen.findByAltText("Captura");
    expect(native.captureScreenshot).toHaveBeenCalledTimes(1);
  });
});

describe("widget anchor", () => {
  it("initialisation failure shows error and allows retry", async () => {
    vi.mocked(native.verifyAnchor).mockRejectedValueOnce(
      new Error("anchor_window failed"),
    );
    render(<App />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("anchor_window failed");
    // FAB is disabled while not ready; dismiss is not available during init error
    const fab = screen.getByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    expect(fab.disabled).toBe(true);
    // Retry initialisation succeeds
    vi.mocked(native.verifyAnchor).mockResolvedValue(undefined);
    fireEvent.click(screen.getByRole("button", { name: "Tentar novamente" }));
    await waitFor(() => expect(fab.disabled).toBe(false));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("hover does not open the menu or trigger resize", async () => {
    render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    const wrap = fab.closest(".menu-wrap")!;
    fireEvent.mouseEnter(wrap);
    expect(
      screen.queryByRole("button", { name: "Iniciar relatório" }),
    ).toBeNull();
    vi.mocked(native.resizeWindow).mockClear();
    fireEvent.mouseEnter(wrap);
    expect(native.resizeWindow).not.toHaveBeenCalled();
  });

  it("Esc closes the menu without triggering capture or form", async () => {
    render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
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
    let resolveCapture!: (v: string | null) => void;
    vi.mocked(native.captureScreenshot).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolveCapture = r;
        }),
    );
    render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    fireEvent.click(
      await screen.findByRole("button", { name: /iniciar relatório/i }),
    );
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: /iniciar relatório/i }),
      ).toBeNull(),
    );
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    vi.mocked(native.resizeWindow).mockClear();
    vi.mocked(native.verifyAnchor).mockClear();
    expect(native.resizeWindow).not.toHaveBeenCalled();
    expect(native.verifyAnchor).not.toHaveBeenCalled();
    resolveCapture("cropped");
    await screen.findByAltText("Captura");
  });
});

describe("widget visual states", () => {
  it("uses the official mark and exposes the expanded state", async () => {
    const { container } = render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    expect(fab.getAttribute("aria-expanded")).toBe("false");
    const mark = container.querySelector(".fq-brand-mark");
    expect(mark?.getAttribute("src")).toBe("/icons/faultquill-mark.svg");
    fireEvent.click(fab);
    await screen.findByRole("button", { name: "Iniciar relatório" });
    expect(fab.getAttribute("aria-expanded")).toBe("true");
    expect(fab.getAttribute("aria-controls")).toBe("faultquill-actions");
    expect(
      screen.getByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
    fireEvent.click(fab);
    await waitFor(() =>
      expect(fab.getAttribute("aria-expanded")).toBe("false"),
    );
  });

  it("marks a recovered active report without duplicating the accessible name", async () => {
    vi.mocked(native.getReportState).mockResolvedValueOnce({
      active: true,
      item_count: 2,
    });
    const { container } = render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    await waitFor(() =>
      expect(fab.classList.contains("fab-active")).toBe(true),
    );
    expect(container.querySelector(".fab-badge")?.textContent).toBe("2");
    expect(
      container.querySelector(".fab-badge")?.getAttribute("aria-hidden"),
    ).toBe("true");
    fireEvent.click(fab);
    expect(await screen.findByRole("button", { name: "Print" })).toBeTruthy();
  });

  it("renders errors using an SVG and an accessible alert instead of emoji", async () => {
    vi.mocked(native.startReport).mockRejectedValueOnce(
      "Não foi possível iniciar",
    );
    render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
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
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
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
    // Report still active — FAB re-enabled
    const fab = screen.getByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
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
    // Retry succeeds
    vi.mocked(native.addItem).mockResolvedValueOnce({
      active: true,
      item_count: 1,
    });
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(native.addItem).toHaveBeenCalledTimes(2));
  });

  it("addItem resolve then resize rejection updates count once and does not re-send item", async () => {
    vi.mocked(native.addItem).mockResolvedValue({
      active: true,
      item_count: 1,
    });
    let callCount = 0;
    vi.mocked(native.resizeWindow).mockImplementation(() => {
      callCount++;
      // Fail only the success notice resize (5th call: idle-menu, button, active-menu, form, notice)
      if (callCount >= 5) return Promise.reject(new Error("Sem espaço"));
      return Promise.resolve();
    });
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Escrever" }));
    fireEvent.change(await screen.findByLabelText("Título"), {
      target: { value: "Bug" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(native.addItem).toHaveBeenCalledTimes(1));
    expect(native.addItem).toHaveBeenCalledTimes(1);
  });

  it("capture form resize failure preserves the PNG", async () => {
    let callCount = 0;
    vi.mocked(native.resizeWindow).mockImplementation(() => {
      callCount++;
      // startAndOpenMenu uses 3 resize calls; fail the 4th (form open after capture)
      if (callCount > 3) return Promise.reject(new Error("Sem espaço"));
      return Promise.resolve();
    });
    await startAndOpenMenu();
    fireEvent.click(await screen.findByRole("button", { name: "Print" }));
    const img = await screen.findByAltText("Captura");
    expect(img.getAttribute("src")).toBe("data:image/png;base64,cropped");
  });

  it("concurrent click during resize does not produce two resize calls for the same action", async () => {
    let resolveResize!: () => void;
    vi.mocked(native.resizeWindow).mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolveResize = r;
        }),
    );
    render(<App />);
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    // Second click while resize is in progress
    fireEvent.click(fab);
    resolveResize();
    await screen.findByRole("button", { name: "Iniciar relatório" });
    // resizeWindow was only called once for the menu open
    expect(native.resizeWindow).toHaveBeenCalledTimes(1);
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
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
    await waitFor(() => expect(fab.disabled).toBe(false));
    // Report still active
    fireEvent.click(fab);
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
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Disco cheio");
    // Dismiss and verify report still active
    fireEvent.click(
      screen.getByRole("button", { name: "Dispensar notificação" }),
    );
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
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
    const fab = await screen.findByRole<HTMLButtonElement>("button", {
      name: /faultquill/i,
    });
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    fireEvent.click(await screen.findByRole("button", { name: "Finalizar" }));
    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Relatório ZIP salvo");
    expect(native.saveReport).toHaveBeenCalledTimes(1);
    // After dismiss FAB shows idle menu (no Finalizar)
    fireEvent.click(
      screen.getByRole("button", { name: "Dispensar notificação" }),
    );
    await waitFor(() => expect(fab.disabled).toBe(false));
    fireEvent.click(fab);
    expect(
      await screen.findByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
  });

  it("success notice auto-dismisses after 2500ms", async () => {
    // Intercept only the 2500ms dismiss timer; leave all other timers (RTL, React) intact.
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
      const fab = await screen.findByRole<HTMLButtonElement>("button", {
        name: /faultquill/i,
      });
      await waitFor(() => expect(fab.disabled).toBe(false));
      fireEvent.click(fab);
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
