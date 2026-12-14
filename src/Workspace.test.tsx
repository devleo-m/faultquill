import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import Workspace from "./Workspace";
import { listenCaptureShortcut, shortcutStatus } from "./shortcutNative";
vi.mock("./shortcutNative", () => ({
  listenCaptureShortcut: vi.fn(),
  shortcutStatus: vi.fn(),
}));
import {
  updateFinding,
  deleteFinding,
  saveDraftText,
  cancelCapture,
  watchWindowClose,
  captureEvidence,
  createProject,
  discardDraft,
  finalizeSession,
  getWorkspace,
  minimizeWindow,
  saveFinding,
  startSession,
  type WorkspaceSnapshot,
} from "./native";

vi.mock("./native", () => ({
  updateFinding: vi.fn(),
  deleteFinding: vi.fn(),
  getWorkspace: vi.fn(),
  createProject: vi.fn(),
  startSession: vi.fn(),
  finalizeSession: vi.fn(),
  minimizeWindow: vi.fn(),
  captureEvidence: vi.fn(),
  saveFinding: vi.fn(),
  discardDraft: vi.fn(),
  saveDraftText: vi.fn(),
  cancelCapture: vi.fn(),
  watchWindowClose: vi.fn(),
}));
const blank: WorkspaceSnapshot = {
  projects: [],
  sessions: [],
  capture: null,
  project_issues: [],
  recovery_notes: [],
};
const project = { id: "p1", name: "Raycode", output_root: "/tmp/qa" };
const ready: WorkspaceSnapshot = {
  projects: [project],
  sessions: [],
  capture: null,
  project_issues: [],
  recovery_notes: [],
};
const session = {
  id: "s1",
  schema_version: 1,
  project_id: "p1",
  title: "Dashboard",
  status: "active" as const,
  created_at_unix: 1,
  updated_at_unix: 1,
};
const active: WorkspaceSnapshot = {
  projects: [project],
  sessions: [session],
  project_issues: [],
  recovery_notes: [],
  capture: {
    draft_id: null,
    draft_count: 0,
    findings_count: 0,
    findings: [],
    draft_input: null,
  },
};

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(getWorkspace).mockResolvedValue(blank);
  vi.mocked(saveDraftText).mockResolvedValue(undefined);
  vi.mocked(watchWindowClose).mockResolvedValue(() => undefined);
  vi.mocked(listenCaptureShortcut).mockResolvedValue(() => undefined);
  vi.mocked(shortcutStatus).mockResolvedValue(undefined);
});
afterEach(cleanup);

it("creates a project using only the name and native folder selection", async () => {
  vi.mocked(createProject).mockResolvedValue(ready);
  render(<Workspace />);
  const input = await screen.findByLabelText("Project name");
  fireEvent.change(input, { target: { value: "Raycode" } });
  fireEvent.click(screen.getByRole("button", { name: /choose folder/i }));
  expect(await screen.findByLabelText("Project")).toBeTruthy();
  expect(createProject).toHaveBeenCalledExactlyOnceWith("Raycode");
});

it("keeps the draft when folder selection is cancelled", async () => {
  vi.mocked(createProject).mockResolvedValue(null);
  render(<Workspace />);
  const input = await screen.findByLabelText<HTMLInputElement>("Project name");
  fireEvent.change(input, { target: { value: "Raycode" } });
  const button = screen.getByRole<HTMLButtonElement>("button", {
    name: /choose folder/i,
  });
  fireEvent.click(button);
  await waitFor(() => expect(button.disabled).toBe(false));
  expect(input.value).toBe("Raycode");
  expect(screen.queryByLabelText("Project")).toBeNull();
});

it("starts a session and blocks another while active", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(ready);
  vi.mocked(startSession).mockResolvedValue(active);
  render(<Workspace />);
  fireEvent.change(await screen.findByLabelText("Session title"), {
    target: { value: "Dashboard" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Start session" }));
  expect(await screen.findByText("ACTIVE SESSION")).toBeTruthy();
  expect(startSession).toHaveBeenCalledExactlyOnceWith("p1", "Dashboard");
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Start session" })
      .disabled,
  ).toBe(true);
});

it("recovers an active session and finalizes only after confirmation", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(active);
  vi.mocked(finalizeSession).mockResolvedValue({
    projects: [project],
    sessions: [{ ...session, status: "finalized" }],
    capture: null,
    project_issues: [],
    recovery_notes: [],
  });
  render(<Workspace />);
  expect(await screen.findByText("ACTIVE SESSION")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Finalize session" }));
  expect(finalizeSession).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(finalizeSession).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Finalize session" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirm finalization" }));
  await waitFor(() => expect(screen.queryByText("ACTIVE SESSION")).toBeNull());
  expect(finalizeSession).toHaveBeenCalledExactlyOnceWith("s1");
  expect(screen.getByText("Raycode · finalized")).toBeTruthy();
});

it("minimizes without finalizing", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(active);
  vi.mocked(minimizeWindow).mockResolvedValue(undefined);
  render(<Workspace />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Minimize to desktop" }),
  );
  await waitFor(() => expect(minimizeWindow).toHaveBeenCalledTimes(1));
  expect(finalizeSession).not.toHaveBeenCalled();
});

it("requires reload after an ambiguous mutation failure", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(ready);
  vi.mocked(startSession).mockRejectedValue("Write failed");
  render(<Workspace />);
  fireEvent.change(await screen.findByLabelText("Session title"), {
    target: { value: "Dashboard" },
  });
  const button = screen.getByRole<HTMLButtonElement>("button", {
    name: "Start session",
  });
  fireEvent.click(button);
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("Write failed");
  expect(button.disabled).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Reload workspace" }));
  await waitFor(() => expect(button.disabled).toBe(false));
});

const draft: WorkspaceSnapshot = {
  ...active,
  capture: {
    draft_id: "draft-1",
    draft_count: 1,
    findings_count: 0,
    findings: [],
    draft_input: null,
  },
};

it("captures, collects a description and saves without finalizing the session", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(active);
  vi.mocked(captureEvidence).mockResolvedValue(draft);
  vi.mocked(saveFinding).mockResolvedValue({
    ...active,
    capture: {
      draft_id: null,
      draft_count: 0,
      findings_count: 1,
      findings: [saved],
      draft_input: null,
    },
  });
  vi.mocked(minimizeWindow).mockResolvedValue(undefined);
  render(<Workspace />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Capture screenshot" }),
  );
  const desc = await screen.findByLabelText("Problem description");
  expect(captureEvidence).toHaveBeenCalledExactlyOnceWith("s1");
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Finalize session" })
      .disabled,
  ).toBe(true);
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Save & continue testing",
    }).disabled,
  ).toBe(true);
  fireEvent.change(desc, { target: { value: "Button is broken" } });
  fireEvent.click(
    screen.getByRole("button", { name: "Save & continue testing" }),
  );
  expect(await screen.findByText("1 saved findings")).toBeTruthy();
  expect(saveFinding).toHaveBeenCalledExactlyOnceWith("s1", {
    description: "Button is broken",
    expected: "",
    category: "",
    severity: "",
  });
  await waitFor(() => expect(minimizeWindow).toHaveBeenCalledTimes(1));
  expect(finalizeSession).not.toHaveBeenCalled();
});

it("keeps the draft and text when adding another screenshot is cancelled", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  vi.mocked(captureEvidence).mockResolvedValue(null);
  render(<Workspace />);
  const desc = await screen.findByLabelText<HTMLTextAreaElement>(
    "Problem description",
  );
  fireEvent.change(desc, { target: { value: "Keep this" } });
  const button = screen.getByRole<HTMLButtonElement>("button", {
    name: "Add screenshot",
  });
  fireEvent.click(button);
  await waitFor(() => expect(button.disabled).toBe(false));
  expect(desc.value).toBe("Keep this");
  expect(screen.getByText("1 image attached")).toBeTruthy();
});

it("requires explicit discard confirmation and clears draft on success", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  vi.mocked(discardDraft).mockResolvedValue(active);
  render(<Workspace />);
  fireEvent.click(await screen.findByRole("button", { name: "Discard draft" }));
  expect(discardDraft).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Confirm discard" }));
  expect(
    await screen.findByRole("button", { name: "Capture screenshot" }),
  ).toBeTruthy();
  expect(discardDraft).toHaveBeenCalledExactlyOnceWith("s1");
});

it("keeps typed text on save failure and requires reload", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  vi.mocked(saveFinding).mockRejectedValue("Disk write failed");
  render(<Workspace />);
  const desc = await screen.findByLabelText<HTMLTextAreaElement>(
    "Problem description",
  );
  fireEvent.change(desc, { target: { value: "Preserve me" } });
  fireEvent.click(
    screen.getByRole("button", { name: "Save & continue testing" }),
  );
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(desc.value).toBe("Preserve me");
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Save & continue testing",
    }).disabled,
  ).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Reload workspace" }));
  await waitFor(() =>
    expect(
      screen.getByRole<HTMLButtonElement>("button", {
        name: "Save & continue testing",
      }).disabled,
    ).toBe(false),
  );
  expect(desc.value).toBe("Preserve me");
});

it("debounces text writes and flushes the latest text before adding evidence", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  vi.mocked(captureEvidence).mockResolvedValue(null);
  render(<Workspace />);
  const desc = await screen.findByLabelText("Problem description");
  fireEvent.change(desc, { target: { value: "First" } });
  fireEvent.change(desc, { target: { value: "Latest" } });
  expect(saveDraftText).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Add screenshot" }));
  await waitFor(() => expect(captureEvidence).toHaveBeenCalledTimes(1));
  expect(saveDraftText).toHaveBeenCalledExactlyOnceWith("s1", "draft-1", {
    description: "Latest",
    expected: "",
    category: "",
    severity: "",
  });
  expect(vi.mocked(saveDraftText).mock.invocationCallOrder[0]).toBeLessThan(
    vi.mocked(captureEvidence).mock.invocationCallOrder[0],
  );
});

it("restores text supplied by persisted draft", async () => {
  vi.mocked(getWorkspace).mockResolvedValue({
    ...draft,
    capture: {
      ...draft.capture!,
      draft_input: {
        description: "Recovered",
        expected: "Expected",
        category: "visual",
        severity: "medium",
      },
    },
  });
  render(<Workspace />);
  expect(
    (await screen.findByLabelText<HTMLTextAreaElement>("Problem description"))
      .value,
  ).toBe("Recovered");
});

it("allows explicit cancel while native capture is pending", async () => {
  let complete!: (value: null) => void;
  vi.mocked(getWorkspace).mockResolvedValue(active);
  vi.mocked(captureEvidence).mockReturnValue(
    new Promise((resolve) => {
      complete = resolve;
    }),
  );
  vi.mocked(cancelCapture).mockResolvedValue(true);
  render(<Workspace />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Capture screenshot" }),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Cancel capture" }),
  );
  await waitFor(() => expect(cancelCapture).toHaveBeenCalledTimes(1));
  complete(null);
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Cancelling…" })).toBeNull(),
  );
});

it("displays healthy history but prevents mutations when recovery fails", async () => {
  vi.mocked(getWorkspace).mockResolvedValue({
    ...active,
    project_issues: [{ project_id: "p1", message: "Missing folder" }],
  });
  render(<Workspace />);
  expect(await screen.findByText(/Workspace is read-only/)).toBeTruthy();
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Capture screenshot",
    }).disabled,
  ).toBe(true);
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Reload workspace" })
      .disabled,
  ).toBe(false);
});

it("flushes pending draft text when normal window close is requested", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  render(<Workspace />);
  const desc = await screen.findByLabelText("Problem description");
  fireEvent.change(desc, { target: { value: "Before close" } });
  const handler = vi.mocked(watchWindowClose).mock.calls[0][0];
  const event = { preventDefault: vi.fn() } as unknown as Parameters<
    typeof handler
  >[0];
  // The actual close event is provided by Tauri; this test exercises the handler.
  await handler(event);
  expect(saveDraftText).toHaveBeenCalledExactlyOnceWith("s1", "draft-1", {
    description: "Before close",
    expected: "",
    category: "",
    severity: "",
  });
  expect(event.preventDefault).not.toHaveBeenCalled();
});

const saved = {
  id: "FQ-001",
  input: { description: "Original", expected: "", category: "", severity: "" },
  evidence_count: 1,
  created_at_unix: 1,
};
const withFinding: WorkspaceSnapshot = {
  ...active,
  capture: { ...active.capture!, findings_count: 1, findings: [saved] },
};
it("keeps editing isolated and saves existing finding", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(withFinding);
  vi.mocked(updateFinding).mockResolvedValue(withFinding);
  render(<Workspace />);
  fireEvent.click(await screen.findByRole("button", { name: "Edit" }));
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Capture screenshot",
    }).disabled,
  ).toBe(true);
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Finalize session" })
      .disabled,
  ).toBe(true);
  fireEvent.change(screen.getByLabelText("Problem description"), {
    target: { value: "Changed" },
  });
  const handler = vi.mocked(watchWindowClose).mock.calls[0][0];
  const event = { preventDefault: vi.fn() } as unknown as Parameters<
    typeof handler
  >[0];
  await handler(event);
  expect(event.preventDefault).toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() =>
    expect(updateFinding).toHaveBeenCalledExactlyOnceWith("s1", "FQ-001", {
      ...saved.input,
      description: "Changed",
    }),
  );
  expect(await screen.findByRole("button", { name: "Edit" })).toBeTruthy();
});
it("requires explicit confirmation before deleting", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(withFinding);
  vi.mocked(deleteFinding).mockResolvedValue(active);
  render(<Workspace />);
  fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
  expect(deleteFinding).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Confirm delete" }));
  await waitFor(() =>
    expect(deleteFinding).toHaveBeenCalledExactlyOnceWith("s1", "FQ-001"),
  );
  await waitFor(() => expect(screen.queryByText("FQ-001")).toBeNull());
});
it("prevents window close when draft autosave fails", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  vi.mocked(saveDraftText).mockRejectedValue("Disk full");
  render(<Workspace />);
  const desc = await screen.findByLabelText("Problem description");
  fireEvent.change(desc, { target: { value: "Unsaved" } });
  const handler = vi.mocked(watchWindowClose).mock.calls[0][0];
  const event = {
    preventDefault: vi.fn(),
  } as unknown as Parameters<typeof handler>[0];
  await handler(event);
  expect(saveDraftText).toHaveBeenCalledTimes(1);
  expect(event.preventDefault).toHaveBeenCalled();
});
const draftWithFinding: WorkspaceSnapshot = {
  ...active,
  capture: {
    draft_id: "draft-1",
    draft_count: 1,
    findings_count: 1,
    findings: [saved],
    draft_input: null,
  },
};
it("hides edit and delete controls while a draft is pending", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draftWithFinding);
  render(<Workspace />);
  expect(await screen.findByLabelText("Problem description")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
});

it("prevents normal close if pending draft autosave fails", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(draft);
  vi.mocked(saveDraftText).mockRejectedValue("Disk full");
  render(<Workspace />);
  const desc = await screen.findByLabelText<HTMLTextAreaElement>(
    "Problem description",
  );
  fireEvent.change(desc, { target: { value: "Do not lose this" } });
  const handler = vi.mocked(watchWindowClose).mock.calls[0][0];
  const event = { preventDefault: vi.fn() } as unknown as Parameters<
    typeof handler
  >[0];
  await handler(event);
  expect(event.preventDefault).toHaveBeenCalled();
  expect(await screen.findByText(/Cannot close safely/)).toBeTruthy();
  expect(desc.value).toBe("Do not lose this");
});

it("does not offer editing a committed finding while a draft is pending", async () => {
  vi.mocked(getWorkspace).mockResolvedValue({
    ...draft,
    capture: { ...draft.capture!, findings_count: 1, findings: [saved] },
  });
  render(<Workspace />);
  expect(await screen.findByLabelText("Problem description")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
  expect(updateFinding).not.toHaveBeenCalled();
});

it("uses the normal capture path for a shortcut and suppresses duplicate requests", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(active);
  vi.mocked(captureEvidence).mockResolvedValue(null);
  render(<Workspace />);
  await screen.findByRole("button", { name: "Capture screenshot" });
  const trigger = vi.mocked(listenCaptureShortcut).mock.calls[0][0];
  await act(async () => {
    trigger();
    trigger();
  });
  expect(captureEvidence).toHaveBeenCalledExactlyOnceWith("s1");
});

it("never starts a session or capture on a shortcut without an active session", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(ready);
  render(<Workspace />);
  await screen.findByLabelText("Session title");
  const trigger = vi.mocked(listenCaptureShortcut).mock.calls[0][0];
  await act(async () => {
    trigger();
  });
  expect(startSession).not.toHaveBeenCalled();
  expect(captureEvidence).not.toHaveBeenCalled();
  expect(await screen.findByText(/Shortcut ignored/)).toBeTruthy();
});

it("ignores the shortcut during a committed finding edit", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(withFinding);
  render(<Workspace />);
  fireEvent.click(await screen.findByRole("button", { name: "Edit" }));
  const trigger = vi.mocked(listenCaptureShortcut).mock.calls[0][0];
  await act(async () => {
    trigger();
  });
  expect(captureEvidence).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "Save changes" })).toBeTruthy();
});
