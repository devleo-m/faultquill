import { invoke } from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import {
  createProject,
  finalizeSession,
  getRuntimeInfo,
  getWorkspace,
  minimizeWindow,
  startSession,
} from "./native";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("calls only the read-only runtime command without arguments", async () => {
  const info = { version: "0.1.0", platform: "linux", architecture: "x86_64" };
  vi.mocked(invoke).mockResolvedValueOnce(info);
  expect(await getRuntimeInfo()).toEqual(info);
  expect(invoke).toHaveBeenCalledExactlyOnceWith("runtime_info");
});

it("uses narrow commands and never passes a filesystem path", async () => {
  vi.mocked(invoke).mockClear();
  const snapshot = { projects: [], sessions: [] };
  vi.mocked(invoke)
    .mockResolvedValueOnce(snapshot)
    .mockResolvedValueOnce(null)
    .mockResolvedValueOnce(snapshot)
    .mockResolvedValueOnce(snapshot)
    .mockResolvedValueOnce(undefined);
  await getWorkspace();
  await createProject("Raycode");
  await startSession("p1", "Review");
  await finalizeSession("s1");
  await minimizeWindow();
  expect(vi.mocked(invoke).mock.calls).toEqual([
    ["get_workspace"],
    ["create_project", { name: "Raycode" }],
    ["start_session", { projectId: "p1", title: "Review" }],
    ["finalize_session", { sessionId: "s1" }],
    ["minimize_window"],
  ]);
});
