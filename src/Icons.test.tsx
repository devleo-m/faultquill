import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { BrandMark, Icon, type IconName } from "./Icons";

const names: IconName[] = [
  "camera",
  "pen",
  "flag",
  "play",
  "power",
  "close",
  "trash",
  "check",
  "alert",
  "undo",
  "selection",
];

afterEach(cleanup);

describe("FaultQuill visual primitives", () => {
  it.each(names)("%s uses a decorative 16px SVG", (name) => {
    const { container } = render(<Icon name={name} />);
    const svg = container.querySelector("svg");
    expect(svg?.getAttribute("width")).toBe("16");
    expect(svg?.getAttribute("height")).toBe("16");
    expect(svg?.getAttribute("aria-hidden")).toBe("true");
    expect(svg?.getAttribute("stroke")).toBe("currentColor");
    expect(svg?.getAttribute("focusable")).toBe("false");
  });

  it("uses the official transparent SVG without repeating the button name", () => {
    const { container } = render(
      <button aria-label="FaultQuill">
        <BrandMark />
      </button>,
    );
    expect(screen.getByRole("button", { name: "FaultQuill" })).toBeTruthy();
    const img = container.querySelector("img");
    expect(img?.getAttribute("src")).toBe("/icons/faultquill-mark.svg");
    expect(img?.getAttribute("alt")).toBe("");
    expect(img?.getAttribute("draggable")).toBe("false");
  });
});
