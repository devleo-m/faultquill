import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import Workspace from "./Workspace";
import {
  captureEvidence,
  createProject,
  deleteFinding,
  discardDraft,
  finalizeSession,
  getWorkspace,
  minimizeWindow,
  saveFinding,
  startSession,
  updateFinding,
  type WorkspaceSnapshot,
} from "./native";

vi.mock("./native", () => ({
  getWorkspace: vi.fn(),
  createProject: vi.fn(),
  startSession: vi.fn(),
  finalizeSession: vi.fn(),
  minimizeWindow: vi.fn(),
  captureEvidence: vi.fn(),
  saveFinding: vi.fn(),
  discardDraft: vi.fn(),
  updateFinding: vi.fn(),
  deleteFinding: vi.fn(),
}));
const blank: WorkspaceSnapshot = { projects: [], sessions: [], capture: null };
const project = { id: "p1", name: "Raycode", output_root: "/tmp/qa" };
const ready: WorkspaceSnapshot = {
  projects: [project],
  sessions: [],
  capture: null,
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
  capture: { draft_count: 0, findings: [], draft_input: null },
};

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(getWorkspace).mockResolvedValue(blank);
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
  capture: { draft_count: 1, findings: [], draft_input: null },
};

it("captures, collects a description and saves without finalizing the session", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(active);
  vi.mocked(captureEvidence).mockResolvedValue(draft);
  const finding1 = {
    id: "FQ-001",
    input: {
      description: "Button is broken",
      expected: "",
      category: "",
      severity: "",
    },
    evidence_count: 1,
    created_at_unix: 1,
  };
  vi.mocked(saveFinding).mockResolvedValue({
    ...active,
    capture: { draft_count: 0, findings: [finding1], draft_input: null },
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

const withFinding: WorkspaceSnapshot = {
  projects: [project],
  sessions: [session],
  capture: {
    draft_count: 0,
    findings: [
      {
        id: "FQ-001",
        input: {
          description: "Login broken",
          expected: "",
          category: "",
          severity: "high",
        },
        evidence_count: 1,
        created_at_unix: 1,
      },
    ],
    draft_input: null,
  },
};

it("shows saved findings and allows editing them", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(withFinding);
  vi.mocked(updateFinding).mockResolvedValue(withFinding);
  render(<Workspace />);
  expect(await screen.findByText("FQ-001")).toBeTruthy();
  expect(screen.getByText("Login broken")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  const desc = screen.getByLabelText<HTMLTextAreaElement>(
    "Problem description",
  );
  expect(desc.value).toBe("Login broken");
  fireEvent.change(desc, { target: { value: "Updated description" } });
  fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() => expect(updateFinding).toHaveBeenCalledOnce());
  expect(updateFinding).toHaveBeenCalledWith(
    "s1",
    "FQ-001",
    expect.objectContaining({ description: "Updated description" }),
  );
});

it("requires delete confirmation and removes finding on confirm", async () => {
  vi.mocked(getWorkspace).mockResolvedValue(withFinding);
  vi.mocked(deleteFinding).mockResolvedValue(active);
  render(<Workspace />);
  await screen.findByText("FQ-001");
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  expect(deleteFinding).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(deleteFinding).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirm delete" }));
  await waitFor(() => expect(deleteFinding).toHaveBeenCalledOnce());
  expect(deleteFinding).toHaveBeenCalledWith("s1", "FQ-001");
});
