import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import CaptureEditor, {
  clampPoint,
  imagePoint,
  rectBetween,
} from "./CaptureEditor";
import type { CapturePreview } from "./native";

describe("capture geometry", () => {
  it("maps the center of a scaled image to original pixels", () => {
    expect(
      imagePoint(
        { x: 500, y: 250 },
        { left: 0, top: 0, width: 1000, height: 500 },
        { x: 0, y: 0, width: 2000, height: 1000 },
      ),
    ).toEqual({ x: 1000, y: 500 });
  });
  it("accounts for vertical letterboxing and crop origin", () => {
    const bounds = { x: 100, y: 200, width: 400, height: 200 };
    const viewport = { left: 10, top: 20, width: 400, height: 400 };
    expect(imagePoint({ x: 10, y: 120 }, viewport, bounds)).toEqual({
      x: 100,
      y: 200,
    });
    expect(imagePoint({ x: 410, y: 320 }, viewport, bounds)).toEqual({
      x: 500,
      y: 400,
    });
    expect(imagePoint({ x: -10, y: 999 }, viewport, bounds)).toEqual({
      x: 100,
      y: 400,
    });
  });
  it("normalizes drag in any direction", () => {
    expect(rectBetween({ x: 20, y: 30 }, { x: 5, y: 10 })).toEqual({
      x: 5,
      y: 10,
      width: 15,
      height: 20,
    });
  });
  it("ignores a hidden surface", () => {
    expect(
      imagePoint(
        { x: 0, y: 0 },
        { left: 0, top: 0, width: 0, height: 0 },
        { x: 0, y: 0, width: 100, height: 100 },
      ),
    ).toBeNull();
  });

  it("clamps marks to the full image", () => {
    const whole = { x: 0, y: 0, width: 1920, height: 1080 };
    expect(clampPoint({ x: -20, y: 2000 }, whole)).toEqual({ x: 0, y: 1080 });
  });
});

const preview: CapturePreview = { width: 100, height: 100, image_base64: "x" };

describe("CaptureEditor interactions", () => {
  afterEach(cleanup);

  it("Escape calls onCancel when not busy", () => {
    const onCancel = vi.fn();
    render(
      <CaptureEditor
        preview={preview}
        busy={false}
        error={null}
        onConfirm={vi.fn()}
        onCancel={onCancel}
      />,
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onCancel).toHaveBeenCalledOnce();
  });

  it("Escape is ignored while busy", () => {
    const onCancel = vi.fn();
    render(
      <CaptureEditor
        preview={preview}
        busy={true}
        error={null}
        onConfirm={vi.fn()}
        onCancel={onCancel}
      />,
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onCancel).not.toHaveBeenCalled();
  });

  it("shows error message when provided", () => {
    render(
      <CaptureEditor
        preview={preview}
        busy={false}
        error="Algo deu errado"
        onConfirm={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe("Algo deu errado");
  });

  function editor() {
    const onConfirm = vi.fn();
    render(
      <CaptureEditor
        preview={preview}
        busy={false}
        error={null}
        onConfirm={onConfirm}
        onCancel={vi.fn()}
      />,
    );
    const surface = screen.getByLabelText("Imagem capturada");
    surface.getBoundingClientRect = () =>
      ({ left: 0, top: 0, width: 200, height: 200 }) as DOMRect;
    surface.setPointerCapture = vi.fn();
    surface.hasPointerCapture = () => true;
    surface.releasePointerCapture = vi.fn();
    return { surface, onConfirm };
  }

  function mark(surface: HTMLElement, from = 20, to = 80) {
    fireEvent.pointerDown(surface, { button: 0, clientX: from, clientY: from });
    fireEvent.pointerMove(surface, { clientX: to, clientY: to });
    fireEvent.pointerUp(surface, { clientX: to, clientY: to });
  }

  it("opens ready to mark and can confirm the full screen without any selection", () => {
    const { onConfirm } = editor();
    expect(screen.getByText("Arraste para marcar em vermelho")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /nova seleção/i })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /confirmar/i }));
    expect(onConfirm).toHaveBeenCalledWith(
      { x: 0, y: 0, width: 100, height: 100 },
      [],
    );
  });

  it("the first drag draws red and saves a mark without cropping the image", () => {
    const { surface, onConfirm } = editor();
    mark(surface);
    expect(
      surface.querySelector('rect[stroke="var(--annotation)"]'),
    ).toBeTruthy();
    expect(surface.getAttribute("viewBox")).toBe("0 0 100 100");
    fireEvent.click(screen.getByRole("button", { name: /confirmar/i }));
    expect(onConfirm).toHaveBeenCalledWith(
      { x: 0, y: 0, width: 100, height: 100 },
      [{ x: 10, y: 10, width: 30, height: 30 }],
    );
  });

  it("undo removes only the last mark and clearing keeps the full screen", () => {
    const { surface, onConfirm } = editor();
    mark(surface);
    mark(surface, 100, 180);
    fireEvent.click(screen.getByRole("button", { name: /desfazer/i }));
    fireEvent.click(screen.getByRole("button", { name: /confirmar/i }));
    expect(onConfirm).toHaveBeenLastCalledWith(
      { x: 0, y: 0, width: 100, height: 100 },
      [{ x: 10, y: 10, width: 30, height: 30 }],
    );
    fireEvent.click(screen.getByRole("button", { name: /limpar marcações/i }));
    fireEvent.click(screen.getByRole("button", { name: /confirmar/i }));
    expect(onConfirm).toHaveBeenLastCalledWith(
      { x: 0, y: 0, width: 100, height: 100 },
      [],
    );
    expect(surface.querySelector("rect")).toBeNull();
    mark(surface);
    expect(
      surface.querySelector('rect[stroke="var(--annotation)"]'),
    ).toBeTruthy();
  });

  it("cancelling a drag discards the unfinished mark and restores confirmation", () => {
    const { surface, onConfirm } = editor();
    fireEvent.pointerDown(surface, { button: 0, clientX: 20, clientY: 20 });
    fireEvent.pointerMove(surface, { clientX: 80, clientY: 80 });
    const confirm = screen.getByRole<HTMLButtonElement>("button", {
      name: /confirmar/i,
    });
    expect(confirm.disabled).toBe(true);
    fireEvent.pointerCancel(surface);
    expect(confirm.disabled).toBe(false);
    fireEvent.click(confirm);
    expect(onConfirm).toHaveBeenCalledWith(
      { x: 0, y: 0, width: 100, height: 100 },
      [],
    );
  });

  it("viewBox stays fixed on the whole image regardless of state", () => {
    const { container } = render(
      <CaptureEditor
        preview={preview}
        busy={false}
        error={null}
        onConfirm={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    const svg = container.querySelector("svg.capture-surface");
    expect(svg?.getAttribute("viewBox")).toBe("0 0 100 100");
  });

  it("Cancel button calls onCancel", () => {
    const onCancel = vi.fn();
    render(
      <CaptureEditor
        preview={preview}
        busy={false}
        error={null}
        onConfirm={vi.fn()}
        onCancel={onCancel}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: /cancelar/i }));
    expect(onCancel).toHaveBeenCalledOnce();
  });

  it("Cancel button is disabled when busy", () => {
    render(
      <CaptureEditor
        preview={preview}
        busy={true}
        error={null}
        onConfirm={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    const btn = screen.getByRole("button", { name: /cancelar/i });
    expect((btn as HTMLButtonElement).disabled).toBe(true);
  });
});
