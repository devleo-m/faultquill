import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import SessionReview from "./SessionReview";
import {
  reviewSession,
  regenerateReport,
  openSessionFolder,
  evidencePreview,
  type Review,
} from "./reviewNative";
import type { WorkspaceSnapshot } from "./native";
vi.mock("./reviewNative", () => ({
  reviewSession: vi.fn(),
  regenerateReport: vi.fn(),
  openSessionFolder: vi.fn(),
  evidencePreview: vi.fn(),
}));
const session = {
  schema_version: 1,
  id: "s1",
  project_id: "p1",
  title: "Review",
  status: "finalized" as const,
  created_at_unix: 1,
  updated_at_unix: 2,
};
const data: WorkspaceSnapshot = {
  projects: [{ id: "p1", name: "Demo", output_root: "/tmp/qa" }],
  sessions: [session],
  capture: null,
  project_issues: [],
  recovery_notes: [],
};
const review: Review = {
  session,
  project_name: "Demo",
  findings: [
    {
      id: "FQ-001",
      input: {
        description: "Broken button",
        expected: "Aligned",
        category: "visual",
        severity: "",
      },
      evidence_count: 1,
      created_at_unix: 1,
    },
  ],
  draft_count: 0,
  draft_id: null,
  report_current: false,
  report_warning: "Report missing",
};
const run = async (action: () => Promise<void>) => {
  await action();
};
beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(reviewSession).mockResolvedValue(review);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
it("reviews a finalized session and regenerates a stale report using only IDs", async () => {
  vi.mocked(regenerateReport).mockResolvedValue({
    ...review,
    report_current: true,
    report_warning: null,
  });
  render(<SessionReview data={data} disabled={false} run={run} />);
  fireEvent.click(screen.getByRole("button", { name: "Load session review" }));
  expect(await screen.findByText("Broken button")).toBeTruthy();
  expect(reviewSession).toHaveBeenCalledExactlyOnceWith("p1", "s1");
  fireEvent.click(screen.getByRole("button", { name: "Regenerate report" }));
  expect(await screen.findByText("REPORT.md is current.")).toBeTruthy();
  expect(regenerateReport).toHaveBeenCalledExactlyOnceWith("p1", "s1");
});
it("opens the folder by identity and blocks regeneration in degraded mode", async () => {
  vi.mocked(openSessionFolder).mockResolvedValue(undefined);
  render(
    <SessionReview
      data={{
        ...data,
        project_issues: [{ project_id: "p2", message: "Missing" }],
      }}
      disabled={false}
      run={run}
    />,
  );
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Regenerate report" })
      .disabled,
  ).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Open session folder" }));
  await waitFor(() =>
    expect(openSessionFolder).toHaveBeenCalledExactlyOnceWith("p1", "s1"),
  );
});
it("loads a bounded preview only on demand and revokes the URL when closed", async () => {
  const create = vi.fn(() => "blob:preview");
  const revoke = vi.fn();
  // JSDOM does not implement Blob URL lifecycle; keep the rest of URL intact.
  const NativeURL = URL;
  vi.stubGlobal(
    "URL",
    class extends NativeURL {
      static createObjectURL = create;
      static revokeObjectURL = revoke;
    },
  );
  vi.mocked(evidencePreview).mockResolvedValue([1, 2, 3]);
  render(<SessionReview data={data} disabled={false} run={run} />);
  fireEvent.click(screen.getByRole("button", { name: "Load session review" }));
  const button = await screen.findByRole("button", {
    name: "Preview FQ-001 image 1",
  });
  expect(evidencePreview).not.toHaveBeenCalled();
  fireEvent.click(button);
  expect(
    await screen.findByRole("img", { name: "FQ-001 evidence 1" }),
  ).toBeTruthy();
  expect(evidencePreview).toHaveBeenCalledExactlyOnceWith(
    "p1",
    "s1",
    "FQ-001",
    null,
    1,
  );
  fireEvent.click(screen.getByRole("button", { name: "Close preview" }));
  expect(revoke).toHaveBeenCalledWith("blob:preview");
});
