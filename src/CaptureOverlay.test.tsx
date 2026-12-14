import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import CaptureOverlay from "./CaptureOverlay";
import * as native from "./native";

vi.mock("./native", () => ({
  getCapturePreview: vi.fn(),
  finishCapture: vi.fn(),
  discardCapture: vi.fn(),
}));
vi.mock("./CaptureEditor", () => ({
  default: ({
    busy,
    error,
    onCancel,
    onConfirm,
  }: {
    busy: boolean;
    error: string | null;
    onCancel: () => void;
    onConfirm: (crop: native.Rect, marks: native.Rect[]) => void;
  }) => (
    <>
      {error && <p role="alert">{error}</p>}
      <button disabled={busy} onClick={onCancel}>
        Cancelar editor
      </button>
      <button
        disabled={busy}
        onClick={() => onConfirm({ x: 0, y: 0, width: 10, height: 10 }, [])}
      >
        Confirmar editor
      </button>
    </>
  ),
}));
beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(native.getCapturePreview).mockResolvedValue({
    width: 20,
    height: 20,
    image_base64: "png",
  });
  vi.mocked(native.finishCapture).mockResolvedValue(undefined);
  vi.mocked(native.discardCapture).mockResolvedValue(undefined);
});
afterEach(cleanup);

describe("CaptureOverlay lifecycle", () => {
  it("loads once in StrictMode", async () => {
    render(
      <StrictMode>
        <CaptureOverlay />
      </StrictMode>,
    );
    await screen.findByRole("button", { name: "Cancelar editor" });
    expect(native.getCapturePreview).toHaveBeenCalledTimes(1);
  });
  it("failed cancel allows a second attempt", async () => {
    vi.mocked(native.discardCapture).mockRejectedValueOnce("Captura ocupada");
    render(<CaptureOverlay />);
    const button = await screen.findByRole<HTMLButtonElement>("button", {
      name: "Cancelar editor",
    });
    fireEvent.click(button);
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Captura ocupada",
    );
    await waitFor(() => expect(button.disabled).toBe(false));
    fireEvent.click(button);
    await waitFor(() => expect(native.discardCapture).toHaveBeenCalledTimes(2));
  });
  it("failed confirmation stays editable", async () => {
    vi.mocked(native.finishCapture).mockRejectedValueOnce("Geometria inválida");
    render(<CaptureOverlay />);
    fireEvent.click(
      await screen.findByRole("button", { name: "Confirmar editor" }),
    );
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Geometria inválida",
    );
    const cancel = screen.getByRole<HTMLButtonElement>("button", {
      name: "Cancelar editor",
    });
    await waitFor(() => expect(cancel.disabled).toBe(false));
  });
  it("can cancel if loading fails", async () => {
    vi.mocked(native.getCapturePreview).mockRejectedValueOnce("Sem prévia");
    render(<CaptureOverlay />);
    expect((await screen.findByRole("alert")).textContent).toBe("Sem prévia");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    await waitFor(() => expect(native.discardCapture).toHaveBeenCalledOnce());
  });
  it("Escape cancels while loading", async () => {
    vi.mocked(native.getCapturePreview).mockImplementationOnce(
      () => new Promise(() => {}),
    );
    render(<CaptureOverlay />);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(native.discardCapture).toHaveBeenCalledOnce());
  });
});
