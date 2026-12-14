import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import CaptureEditor, { imagePoint, rectBetween } from "./CaptureEditor";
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
  it("Confirmar button is absent before a region is selected", () => {
    render(
      <CaptureEditor
        preview={preview}
        busy={false}
        error={null}
        onConfirm={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(screen.queryByRole("button", { name: "Confirmar" })).toBeNull();
    expect(screen.getByRole("button", { name: "Cancelar" })).toBeTruthy();
  });
});
