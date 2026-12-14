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
  widgetToggle: vi.fn(),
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
  vi.mocked(native.widgetToggle).mockResolvedValue(undefined);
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
  it("click calls widgetToggle only", async () => {
    render(<Widget />);
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "FaultQuill" })
          .disabled,
      ).toBe(false),
    );
    fireEvent.click(screen.getByRole("button", { name: "FaultQuill" }));
    expect(native.widgetToggle).toHaveBeenCalledOnce();
  });

  it("disabled during busy — click does not call widgetToggle", async () => {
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
    expect(native.widgetToggle).not.toHaveBeenCalled();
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
    // Emitting after unmount should not throw or update
    expect(() =>
      emitState({ ...base, revision: 10, busy: true }),
    ).not.toThrow();
  });
});
