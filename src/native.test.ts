import { invoke } from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import { getRuntimeInfo } from "./native";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("calls only the read-only runtime command without arguments", async () => {
  const info = { version: "0.1.0", platform: "linux", architecture: "x86_64" };
  vi.mocked(invoke).mockResolvedValueOnce(info);
  expect(await getRuntimeInfo()).toEqual(info);
  expect(invoke).toHaveBeenCalledExactlyOnceWith("runtime_info");
});
