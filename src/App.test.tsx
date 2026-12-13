import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { getRuntimeInfo, type RuntimeInfo } from "./native";

vi.mock("./Workspace", () => ({ default: () => null }));
vi.mock("./native", () => ({ getRuntimeInfo: vi.fn() }));
const getInfo = vi.mocked(getRuntimeInfo);
const info: RuntimeInfo = {
  version: "0.1.0",
  platform: "linux",
  architecture: "x86_64",
};

beforeEach(() => {
  getInfo.mockReset();
});
afterEach(cleanup);

describe("desktop foundation", () => {
  it("does not claim a native connection before checking", () => {
    render(<App />);
    expect(screen.getByText("Native connection not checked yet.")).toBeTruthy();
    expect(getInfo).not.toHaveBeenCalled();
  });

  it("renders metadata returned by Rust", async () => {
    getInfo.mockResolvedValueOnce(info);
    render(<App />);
    fireEvent.click(screen.getByRole("button"));
    expect(await screen.findByText("Native connection verified.")).toBeTruthy();
    expect(screen.getByText("0.1.0")).toBeTruthy();
    expect(screen.getByText("linux")).toBeTruthy();
    expect(screen.getByText("x86_64")).toBeTruthy();
    expect(getInfo).toHaveBeenCalledTimes(1);
  });

  it("disables repeated checks while a request is pending", async () => {
    let complete!: (value: RuntimeInfo) => void;
    getInfo.mockReturnValueOnce(
      new Promise((resolve) => {
        complete = resolve;
      }),
    );
    render(<App />);
    const button = screen.getByRole<HTMLButtonElement>("button");
    fireEvent.click(button);
    expect(button.disabled).toBe(true);
    expect(getInfo).toHaveBeenCalledTimes(1);
    complete(info);
    expect(await screen.findByText("Native connection verified.")).toBeTruthy();
    expect(button.disabled).toBe(false);
  });

  it("reports failure and allows retry", async () => {
    getInfo.mockRejectedValueOnce(new Error("private internal error"));
    getInfo.mockResolvedValueOnce(info);
    render(<App />);
    fireEvent.click(screen.getByRole("button"));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByText("private internal error")).toBeNull();
    fireEvent.click(screen.getByRole("button"));
    expect(await screen.findByText("Native connection verified.")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
