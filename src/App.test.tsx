import { describe, it, expect, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import App from "./App";

// Stub Tauri IPC — not available in jsdom.
vi.mock("./native", () => ({
  getReportState: vi.fn().mockResolvedValue({ active: false, item_count: 0 }),
  startReport: vi.fn(),
  cancelReport: vi.fn(),
  captureScreenshot: vi.fn(),
  addItem: vi.fn(),
  saveReport: vi.fn(),
  startDragging: vi.fn(),
  resizeWindow: vi.fn(),
}));

describe("App", () => {
  it("renders the floating button", async () => {
    render(<App />);
    expect(screen.getByRole("button", { name: /faultquill/i })).toBeTruthy();
  });
});
