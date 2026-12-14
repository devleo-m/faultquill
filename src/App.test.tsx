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

function fireOpen(focus = false) {
  const handler = listenerMap.get("fq:widget-open");
  if (!handler) throw new Error("fq:widget-open listener not registered");
  act(() => handler(focus));
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

async function idle(menuOpen: boolean, active?: boolean) {
  await waitFor(() =>
    expect(native.publishWidget).toHaveBeenLastCalledWith(
      expect.objectContaining({
        ready: true,
        busy: false,
        menu_open: menuOpen,
        ...(active === undefined ? {} : { active }),
      }),
    ),
  );
}

async function enabled(name: string | RegExp) {
  const button = await screen.findByRole<HTMLButtonElement>("button", { name });
  await waitFor(() => expect(button.disabled).toBe(false));
  return button;
}

async function click(name: string | RegExp) {
  fireEvent.click(await enabled(name));
}

async function initial(active = false, count = 0) {
  vi.mocked(native.getReportState).mockResolvedValue({
    active,
    item_count: count,
  });
  render(<App />);
  await waitFor(() => expect(listenerMap.has("fq:widget-open")).toBe(true));
  await idle(false, active);
}

async function open(active: boolean, focus = false) {
  fireOpen(focus);
  await enabled(active ? "Print" : "Iniciar relatório");
  await idle(true, active);
}

async function startAndOpenMenu() {
  await initial();
  await open(false);
  await click("Iniciar relatório");
  await waitFor(() =>
    expect(
      screen.queryByRole("button", { name: "Iniciar relatório" }),
    ).toBeNull(),
  );
  await idle(false, true);
  await open(true);
}

async function dismiss(role: "alert" | "status", active: boolean) {
  const before = vi.mocked(native.hidePanel).mock.calls.length;
  await click("Dispensar notificação");
  await waitFor(() => {
    expect(native.hidePanel).toHaveBeenCalledTimes(before + 1);
    expect(screen.queryByRole(role)).toBeNull();
  });
  await idle(false, active);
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
  vi.mocked(native.pointerInMenu).mockResolvedValue(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("widget capture", () => {
  it("retains the finished image and opens the form", async () => {
    await startAndOpenMenu();
    await click("Print");
    const preview = await screen.findByAltText("Captura");
    expect(preview.getAttribute("src")).toBe("data:image/png;base64,cropped");
    await enabled("Cancelar");
    fireEvent.change(screen.getByLabelText("Título"), {
      target: { value: "Bug" },
    });
    await click("Salvar");
    await waitFor(() =>
      expect(native.addItem).toHaveBeenCalledWith("Bug", "", "cropped"),
    );
  });

  it("cancels without saving when captureScreenshot returns null", async () => {
    vi.mocked(native.captureScreenshot).mockResolvedValue(null);
    await startAndOpenMenu();
    const before = vi.mocked(native.hidePanel).mock.calls.length;
    await click("Print");
    await waitFor(() =>
      expect(native.hidePanel).toHaveBeenCalledTimes(before + 2),
    );
    await idle(false, true);
    expect(native.addItem).not.toHaveBeenCalled();
    expect(screen.queryByAltText("Captura")).toBeNull();
  });

  it("shows a native capture failure as a notice and allows retry", async () => {
    vi.mocked(native.captureScreenshot).mockRejectedValueOnce(
      "Permissão de captura negada",
    );
    await startAndOpenMenu();
    await click("Print");
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Permissão de captura negada",
    );
    expect(native.addItem).not.toHaveBeenCalled();
    await dismiss("alert", true);
    await open(true);
    await click("Print");
    expect(await screen.findByAltText("Captura")).toBeTruthy();
    expect(native.captureScreenshot).toHaveBeenCalledTimes(2);
  });

  it("image is preserved and form is shown; cancelling form does not save item", async () => {
    await startAndOpenMenu();
    await click("Print");
    await screen.findByAltText("Captura");
    await click("Cancelar");
    await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
    await idle(false, true);
    expect(native.addItem).not.toHaveBeenCalled();
  });

  it("second Print click while busy does not start a second capture", async () => {
    const pending = deferred<string | null>();
    vi.mocked(native.captureScreenshot).mockReturnValueOnce(pending.promise);
    await startAndOpenMenu();
    await click("Print");
    await waitFor(() => expect(native.captureScreenshot).toHaveBeenCalled());
    const print = screen.queryByRole("button", { name: "Print" });
    if (print) fireEvent.click(print);
    fireOpen();
    await act(async () => pending.resolve("cropped"));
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
    expect((await screen.findByRole("alert")).textContent).toContain(
      "store failed",
    );
    vi.mocked(native.getReportState).mockResolvedValue({
      active: false,
      item_count: 0,
    });
    await click("Tentar novamente");
    await idle(false, false);
  });

  it("hover on the panel root does not open the menu or call showPanel", async () => {
    await initial();
    vi.mocked(native.showPanel).mockClear();
    const panel = document.querySelector(".panel-root");
    if (panel) fireEvent.mouseEnter(panel);
    expect(native.showPanel).not.toHaveBeenCalled();
  });

  it("Esc closes the menu without triggering capture or form", async () => {
    await startAndOpenMenu();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Print" })).toBeNull(),
    );
    await idle(false, true);
    expect(native.captureScreenshot).not.toHaveBeenCalled();
  });

  it("print does not call showPanel during capture", async () => {
    const pending = deferred<string | null>();
    vi.mocked(native.captureScreenshot).mockReturnValueOnce(pending.promise);
    await startAndOpenMenu();
    vi.mocked(native.showPanel).mockClear();
    await click("Print");
    await waitFor(() => expect(native.captureScreenshot).toHaveBeenCalled());
    expect(native.showPanel).not.toHaveBeenCalled();
    await act(async () => pending.resolve("cropped"));
    await screen.findByAltText("Captura");
  });

  it("publishWidget receives ready:true once listener is registered", async () => {
    await initial();
    expect(listenerMap.has("fq:widget-open")).toBe(true);
  });
});

describe("widget visual states", () => {
  it("panel menu expands when open fires", async () => {
    await initial();
    await open(false);
    fireOpen(false);
    expect(
      screen.queryByRole("button", { name: "Iniciar relatório" }),
    ).not.toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "Iniciar relatório" }),
      ).toBeNull(),
    );
    await idle(false, false);
  });

  it("renders errors using an SVG and an accessible alert instead of emoji", async () => {
    vi.mocked(native.startReport).mockRejectedValueOnce(
      "Não foi possível iniciar",
    );
    await initial();
    await open(false);
    await click("Iniciar relatório");
    const alert = await screen.findByRole("alert");
    expect(alert.getAttribute("data-kind")).toBe("error");
    expect(alert.textContent).toContain("Não foi possível iniciar");
    expect(alert.querySelector("svg")).toBeTruthy();
  });
});

describe("active menu actions", () => {
  it("active menu has exactly Print, Escrever and Finalizar without Descartar", async () => {
    await initial(true);
    await open(true);
    expect(
      screen.getAllByRole("button").map((b) => b.textContent?.trim()),
    ).toEqual(["Print", "Escrever", "Finalizar"]);
    expect(screen.queryByRole("button", { name: "Descartar" })).toBeNull();
  });

  it("blur on menu closes it without calling cancelReport", async () => {
    await startAndOpenMenu();
    fireEvent.blur(window);
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Print" })).toBeNull(),
    );
    await idle(false, true);
    expect(native.cancelReport).not.toHaveBeenCalled();
  });

  it("blur on form preserves content and keeps form visible", async () => {
    await startAndOpenMenu();
    await click("Escrever");
    const title = await screen.findByLabelText<HTMLInputElement>("Título");
    await waitFor(() => expect(title.disabled).toBe(false));
    fireEvent.change(title, { target: { value: "Meu título" } });
    fireEvent.blur(window);
    expect(title.value).toBe("Meu título");
    expect(screen.getByRole("form")).toBeTruthy();
  });

  it("Esc on form cancels item without destroying report", async () => {
    await startAndOpenMenu();
    await click("Escrever");
    await enabled("Cancelar");
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
    await idle(false, true);
    expect(native.addItem).not.toHaveBeenCalled();
    expect(native.cancelReport).not.toHaveBeenCalled();
  });

  it("double submit calls addItem only once", async () => {
    const pending = deferred<native.ReportState>();
    vi.mocked(native.addItem).mockReturnValueOnce(pending.promise);
    await startAndOpenMenu();
    await click("Escrever");
    await enabled("Cancelar");
    fireEvent.change(screen.getByLabelText("Título"), {
      target: { value: "Bug" },
    });
    await click("Salvar");
    fireEvent.submit(screen.getByRole("form"));
    expect(native.addItem).toHaveBeenCalledTimes(1);
    await act(async () => pending.resolve({ active: true, item_count: 1 }));
    await screen.findByRole("status");
  });

  it("addItem rejection preserves form content and allows retry", async () => {
    vi.mocked(native.addItem).mockRejectedValueOnce("Disco cheio");
    await startAndOpenMenu();
    await click("Escrever");
    await enabled("Cancelar");
    fireEvent.change(screen.getByLabelText("Título"), {
      target: { value: "Bug" },
    });
    await click("Salvar");
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Disco cheio",
    );
    expect(screen.getByLabelText<HTMLInputElement>("Título").value).toBe("Bug");
    await click("Salvar");
    await waitFor(() => expect(native.addItem).toHaveBeenCalledTimes(2));
  });

  it("addItem resolve then showPanel rejection does not re-send item", async () => {
    await startAndOpenMenu();
    vi.mocked(native.showPanel).mockImplementation((kind) => {
      if (kind === "success") return Promise.reject(new Error("Sem espaço"));
      return Promise.resolve();
    });
    await click("Escrever");
    await enabled("Cancelar");
    fireEvent.change(screen.getByLabelText("Título"), {
      target: { value: "Bug" },
    });
    await click("Salvar");
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain("Sem espaço"),
    );
    expect(native.addItem).toHaveBeenCalledTimes(1);
  });

  it("capture form showPanel failure preserves the PNG", async () => {
    vi.mocked(native.showPanel).mockImplementation((kind) => {
      if (kind === "form") return Promise.reject(new Error("Sem espaço"));
      return Promise.resolve();
    });
    await startAndOpenMenu();
    await click("Print");
    const img = await screen.findByAltText("Captura");
    expect(img.getAttribute("src")).toBe("data:image/png;base64,cropped");
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Sem espaço",
    );
  });

  it("concurrent open during showPanel does not produce two showPanel calls", async () => {
    const pending = deferred<void>();
    vi.mocked(native.showPanel).mockReturnValueOnce(pending.promise);
    await initial();
    fireOpen();
    fireOpen();
    expect(native.showPanel).toHaveBeenCalledTimes(1);
    await act(async () => pending.resolve(undefined));
    await enabled("Iniciar relatório");
    expect(native.showPanel).toHaveBeenCalledTimes(1);
  });

  it("open while menu already open (hover) does nothing", async () => {
    await initial();
    await open(false);
    vi.mocked(native.showPanel).mockClear();
    fireOpen(false);
    expect(native.showPanel).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
  });

  it("open with focus=true while menu open calls showPanel to focus", async () => {
    await initial();
    await open(false);
    vi.mocked(native.showPanel).mockClear();
    fireOpen(true);
    await waitFor(() =>
      expect(native.showPanel).toHaveBeenCalledWith("idle_menu", true),
    );
  });

  it("open during capture (capturing view) is ignored", async () => {
    const pending = deferred<string | null>();
    vi.mocked(native.captureScreenshot).mockReturnValueOnce(pending.promise);
    await initial(true);
    await open(true);
    await click("Print");
    await waitFor(() => expect(native.captureScreenshot).toHaveBeenCalled());
    vi.mocked(native.showPanel).mockClear();
    fireOpen(false);
    expect(native.showPanel).not.toHaveBeenCalled();
    await act(async () => pending.resolve(null));
    await idle(false, true);
  });

  it("closes the menu after the pointer leaves the widget, gap and panel", async () => {
    await initial();
    await open(false);
    vi.mocked(native.pointerInMenu).mockResolvedValue(false);
    await waitFor(() => {
      expect(native.hidePanel).toHaveBeenCalledTimes(1);
      expect(
        screen.queryByRole("button", { name: "Iniciar relatório" }),
      ).toBeNull();
    });
    await idle(false, false);
    expect(native.startReport).not.toHaveBeenCalled();
  });

  it("keeps the menu open while crossing the gap into the panel", async () => {
    await initial();
    await open(false);
    // Native hit testing includes the corridor between the two windows.
    vi.mocked(native.pointerInMenu).mockResolvedValue(true);
    await waitFor(() =>
      expect(vi.mocked(native.pointerInMenu).mock.calls.length).toBeGreaterThan(
        6,
      ),
    );
    expect(native.hidePanel).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
  });

  it("cancels pending hover dismissal when the pointer returns", async () => {
    await initial();
    await open(false);
    vi.mocked(native.pointerInMenu)
      .mockResolvedValueOnce(false)
      .mockResolvedValueOnce(false)
      .mockResolvedValue(true);
    await waitFor(() =>
      expect(vi.mocked(native.pointerInMenu).mock.calls.length).toBeGreaterThan(
        8,
      ),
    );
    expect(native.hidePanel).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
  });

  it("hover tracking pointerInMenu error is recoverable — menu stays open", async () => {
    vi.mocked(native.pointerInMenu).mockRejectedValue(new Error("IPC error"));
    await initial();
    await open(false);
    await waitFor(() => expect(native.pointerInMenu).toHaveBeenCalled());
    expect(
      screen.getByRole("button", { name: "Iniciar relatório" }),
    ).toBeTruthy();
  });
});

describe("finalize flow", () => {
  it("cancelled dialog keeps report active and count intact", async () => {
    vi.mocked(native.saveReport).mockResolvedValue(false);
    await initial(true, 2);
    await open(true);
    await click("Finalizar");
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Finalizar" })).toBeNull(),
    );
    await idle(false, true);
    expect(native.publishWidget).toHaveBeenLastCalledWith(
      expect.objectContaining({ item_count: 2 }),
    );
    await open(true);
  });

  it("rejected finalize shows error and report remains active", async () => {
    vi.mocked(native.saveReport).mockRejectedValueOnce("Disco cheio");
    await initial(true, 1);
    await open(true);
    await click("Finalizar");
    expect((await screen.findByRole("alert")).textContent).toContain(
      "Disco cheio",
    );
    await dismiss("alert", true);
    await open(true);
  });

  it("successful finalize sets state inactive with correct message and one saveReport call", async () => {
    await initial(true, 1);
    await open(true);
    await click("Finalizar");
    expect((await screen.findByRole("status")).textContent).toContain(
      "Relatório salvo: PDF, ODT e ZIP",
    );
    expect(native.saveReport).toHaveBeenCalledTimes(1);
    await dismiss("status", false);
    await open(false);
  });

  it("success notice auto-dismisses after 2500ms and only after native show completes", async () => {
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
    const pending = deferred<void>();
    vi.mocked(native.showPanel).mockImplementation((kind) =>
      kind === "success" ? pending.promise : Promise.resolve(),
    );
    await initial(true, 1);
    await open(true);
    await click("Finalizar");
    await screen.findByRole("status");
    expect(dismissCallback).toBeNull();
    await act(async () => pending.resolve(undefined));
    await idle(false, false);
    await waitFor(() => expect(dismissCallback).not.toBeNull());
    await act(async () => {
      dismissCallback!();
    });
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    await idle(false, false);
  });

  it("dismiss holds the lock until native hide completes and prevents a stale hide from closing a new menu", async () => {
    vi.mocked(native.saveReport).mockRejectedValueOnce("Disco cheio");
    await initial(true, 1);
    await open(true);
    await click("Finalizar");
    await screen.findByRole("alert");
    const pending = deferred<void>();
    vi.mocked(native.hidePanel).mockReturnValueOnce(pending.promise);
    await click("Dispensar notificação");
    vi.mocked(native.showPanel).mockClear();
    fireOpen();
    expect(native.showPanel).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toBeTruthy();
    await act(async () => pending.resolve(undefined));
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    await idle(false, true);
    await open(true);
  });

  it("failed hide is reported instead of becoming an unhandled rejection", async () => {
    vi.mocked(native.saveReport).mockRejectedValueOnce("Disco cheio");
    await initial(true, 1);
    await open(true);
    await click("Finalizar");
    await screen.findByRole("alert");
    vi.mocked(native.hidePanel).mockRejectedValueOnce(
      new Error("Falha ao ocultar"),
    );
    await click("Dispensar notificação");
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain(
        "Falha ao ocultar",
      ),
    );
    await dismiss("alert", true);
    await open(true);
  });
});
