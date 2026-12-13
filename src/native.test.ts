import { invoke } from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import {
  updateFinding,
  deleteFinding,
  saveDraftText,
  cancelCapture,
  captureEvidence,
  createProject,
  discardDraft,
  finalizeSession,
  getRuntimeInfo,
  getWorkspace,
  minimizeWindow,
  saveFinding,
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
  const snapshot = { projects: [], sessions: [], capture: null };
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

it("exposes only session IDs and validated finding input for capture operations", async () => {
  vi.mocked(invoke).mockClear();
  const input = {
    description: "Test",
    expected: "",
    category: "",
    severity: "",
  };
  await captureEvidence("s1");
  await saveFinding("s1", input);
  await discardDraft("s1");
  expect(vi.mocked(invoke).mock.calls).toEqual([
    ["capture_evidence", { sessionId: "s1" }],
    ["save_finding", { sessionId: "s1", input }],
    ["discard_draft", { sessionId: "s1" }],
  ]);
});

it("uses draft identity and a narrow cancellation command", async () => {
  vi.mocked(invoke).mockClear();
  const input = {
    description: "Draft",
    expected: "",
    category: "",
    severity: "",
  };
  await saveDraftText("s1", "d1", input);
  await cancelCapture();
  expect(vi.mocked(invoke).mock.calls).toEqual([
    ["save_draft_text", { sessionId: "s1", draftId: "d1", input }],
    ["cancel_capture"],
  ]);
});

it("uses narrow edit and delete commands", async () => {
  vi.mocked(invoke).mockClear();
  const input = {
    description: "Fixed",
    expected: "",
    category: "",
    severity: "",
  };
  await updateFinding("s1", "FQ-001", input);
  await deleteFinding("s1", "FQ-001");
  expect(vi.mocked(invoke).mock.calls).toEqual([
    ["update_finding", { sessionId: "s1", findingId: "FQ-001", input }],
    ["delete_finding", { sessionId: "s1", findingId: "FQ-001" }],
  ]);
});
