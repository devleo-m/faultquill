import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import ObservationForm from "./ObservationForm";

const defaults = {
  image: null,
  title: "",
  text: "",
  busy: false,
  error: null,
  onTitle: vi.fn(),
  onText: vi.fn(),
  onSave: vi.fn(),
  onCancel: vi.fn(),
};
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("ObservationForm", () => {
  it("does not allow an empty text observation", () => {
    render(<ObservationForm {...defaults} />);
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Salvar" })
        .disabled,
    ).toBe(true);
    expect(screen.queryByAltText("Captura")).toBeNull();
  });
  it("accepts a text-only observation", () => {
    const save = vi.fn();
    render(<ObservationForm {...defaults} title="Bug" onSave={save} />);
    fireEvent.submit(screen.getByRole("form"));
    expect(save).toHaveBeenCalledTimes(1);
  });
  it("accepts an image-only observation without transforming the PNG", () => {
    const save = vi.fn();
    render(<ObservationForm {...defaults} image="originalPNG" onSave={save} />);
    expect(screen.getByAltText("Captura").getAttribute("src")).toBe(
      "data:image/png;base64,originalPNG",
    );
    fireEvent.submit(screen.getByRole("form"));
    expect(save).toHaveBeenCalledTimes(1);
  });
  it("keeps content and reports errors", () => {
    render(
      <ObservationForm
        {...defaults}
        title="Bug"
        text="Detalhe"
        image="png"
        error="Disco cheio"
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe("Disco cheio");
    expect(screen.getByLabelText<HTMLInputElement>("Título").value).toBe("Bug");
    expect(screen.getByLabelText<HTMLTextAreaElement>("Texto").value).toBe(
      "Detalhe",
    );
    expect(screen.getByAltText("Captura")).toBeTruthy();
  });
  it("blocks submit and cancellation while saving", () => {
    const save = vi.fn();
    const cancel = vi.fn();
    render(
      <ObservationForm
        {...defaults}
        title="Bug"
        busy
        onSave={save}
        onCancel={cancel}
      />,
    );
    fireEvent.submit(screen.getByRole("form"));
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(save).not.toHaveBeenCalled();
    expect(cancel).not.toHaveBeenCalled();
    expect(screen.getByLabelText<HTMLInputElement>("Título").disabled).toBe(
      true,
    );
  });
  it("close and Cancel do not submit", () => {
    const cancel = vi.fn();
    const save = vi.fn();
    render(
      <ObservationForm
        {...defaults}
        title="Bug"
        onCancel={cancel}
        onSave={save}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Fechar formulário" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(cancel).toHaveBeenCalledTimes(2);
    expect(save).not.toHaveBeenCalled();
  });
});
