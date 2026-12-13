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
  createProject,
  finalizeSession,
  getWorkspace,
  minimizeWindow,
  startSession,
  type WorkspaceSnapshot,
} from "./native";

vi.mock("./native", () => ({
  getWorkspace: vi.fn(),
  createProject: vi.fn(),
  startSession: vi.fn(),
  finalizeSession: vi.fn(),
  minimizeWindow: vi.fn(),
}));
const blank: WorkspaceSnapshot = { projects: [], sessions: [] };
const project = { id: "p1", name: "Raycode", output_root: "/tmp/qa" };
const ready: WorkspaceSnapshot = { projects: [project], sessions: [] };
const session = {
  id: "s1",
  schema_version: 1,
  project_id: "p1",
  title: "Dashboard",
  status: "active" as const,
  created_at_unix: 1,
  updated_at_unix: 1,
};
const active: WorkspaceSnapshot = { projects: [project], sessions: [session] };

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
