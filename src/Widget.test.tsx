import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import Widget from "./Widget";
import * as native from "./native";

type ListenHandler = (event: { payload: unknown }) => void;
const listenerMap = new Map<string, ListenHandler>();
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, handler: ListenHandler) => {
    listenerMap.set(event, handler);
    return Promise.resolve(() => listenerMap.delete(event));
  }),
}));

vi.mock("./native", () => ({
  widgetSnapshot: vi.fn(),
  widgetOpen: vi.fn(),
}));

function emitState(snapshot: native.WidgetSnapshot) {
  listenerMap.get("fq:widget-state")?.({ payload: snapshot });
}

const base: native.WidgetSnapshot = {
  revision: 0,
  ready: true,
  active: false,
  item_count: 0,
  busy: false,
  menu_open: false,
};

beforeEach(() => {
  vi.resetAllMocks();
  listenerMap.clear();
  vi.mocked(native.widgetSnapshot).mockResolvedValue(base);
  vi.mocked(native.widgetOpen).mockResolvedValue(undefined);
});
afterEach(cleanup);

describe("Widget snapshot and state", () => {
  it("renders initial snapshot from widgetSnapshot", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    expect(native.widgetSnapshot).toHaveBeenCalledOnce();
  });

  it("event from fq:widget-state updates button state", async () => {
    render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    emitState({ ...base, busy: true });
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(true),
    );
  });

  it("stale revision does not overwrite newer state", async () => {
    render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    emitState({ ...base, revision: 5, busy: false });
    emitState({ ...base, revision: 3, busy: true }); // older — must be ignored
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
  });

  it("shows badge when active with items", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({
      ...base,
      active: true,
      item_count: 3,
    });
    const { container } = render(<Widget />);
    await waitFor(() =>
      expect(container.querySelector(".fab-badge")).toBeTruthy(),
    );
    expect(container.querySelector(".fab-badge")?.textContent).toBe("3");
  });

  it("caps badge at 999+", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({
      ...base,
      active: true,
      item_count: 1500,
    });
    const { container } = render(<Widget />);
    await waitFor(() =>
      expect(container.querySelector(".fab-badge")?.textContent).toBe("999+"),
    );
  });

  it("hides badge when inactive", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({
      ...base,
      active: false,
      item_count: 5,
    });
    const { container } = render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    expect(container.querySelector(".fab-badge")).toBeNull();
  });
});

describe("Widget click behaviour", () => {
  it("click calls widgetOpen(true)", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    fireEvent.click(screen.getByRole("button", { name: "FaultQuill" }));
    expect(native.widgetOpen).toHaveBeenCalledWith(true);
  });

  it("disabled during busy — click does not call widgetOpen", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({
      ...base,
      busy: true,
    });
    render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    const btn = screen.getByRole<HTMLButtonElement>("button", {
      name: "FaultQuill",
    });
    expect(btn.disabled).toBe(true);
    fireEvent.click(btn);
    expect(native.widgetOpen).not.toHaveBeenCalled();
  });

  it("disabled when not ready", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({
      ...base,
      ready: false,
    });
    render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
        .disabled,
    ).toBe(true);
  });
});

describe("Widget hover behaviour", () => {
  it("mouse pointerEnter calls widgetOpen(false) once", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    const btn = screen.getByRole("button", { name: "FaultQuill" });
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    expect(native.widgetOpen).toHaveBeenCalledWith(false);
    expect(native.widgetOpen).toHaveBeenCalledTimes(1);
  });

  it("second pointerEnter without leave does not reopen", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    const btn = screen.getByRole("button", { name: "FaultQuill" });
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    expect(native.widgetOpen).toHaveBeenCalledTimes(1);
  });

  it("pointerLeave re-arms hover", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    const btn = screen.getByRole("button", { name: "FaultQuill" });
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    fireEvent.pointerLeave(btn);
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    expect(native.widgetOpen).toHaveBeenCalledTimes(2);
    expect(native.widgetOpen).toHaveBeenNthCalledWith(1, false);
    expect(native.widgetOpen).toHaveBeenNthCalledWith(2, false);
  });

  it("touch pointerEnter does not call widgetOpen", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    const btn = screen.getByRole("button", { name: "FaultQuill" });
    fireEvent.pointerEnter(btn, { pointerType: "touch" });
    expect(native.widgetOpen).not.toHaveBeenCalled();
  });

  it("busy blocks hover", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({ ...base, busy: true });
    render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    const btn = screen.getByRole("button", { name: "FaultQuill" });
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    expect(native.widgetOpen).not.toHaveBeenCalled();
  });

  it("not-ready blocks hover", async () => {
    vi.mocked(native.widgetSnapshot).mockResolvedValue({
      ...base,
      ready: false,
    });
    render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    const btn = screen.getByRole("button", { name: "FaultQuill" });
    fireEvent.pointerEnter(btn, { pointerType: "mouse" });
    expect(native.widgetOpen).not.toHaveBeenCalled();
  });
});

describe("Widget lifecycle", () => {
  it("removes listener on unmount", async () => {
    const { unmount } = render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    unmount();
    expect(listenerMap.has("fq:widget-state")).toBe(false);
  });

  it("does not update state after unmount", async () => {
    const { unmount } = render(<Widget />);
    await waitFor(() => expect(listenerMap.has("fq:widget-state")).toBe(true));
    unmount();
    expect(() =>
      emitState({ ...base, revision: 10, busy: true }),
    ).not.toThrow();
  });
});
