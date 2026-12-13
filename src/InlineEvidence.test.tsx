import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import InlineEvidence from "./InlineEvidence";
import { evidencePreview } from "./reviewNative";
vi.mock("./reviewNative", () => ({ evidencePreview: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.resetAllMocks();
});
it("loads a draft preview by identity only on demand and releases its URL", async () => {
  const create = vi.fn(() => "blob:inline-preview");
  const revoke = vi.fn();
  const NativeURL = URL;
  vi.stubGlobal(
    "URL",
    class extends NativeURL {
      static createObjectURL = create;
      static revokeObjectURL = revoke;
    },
  );
  vi.mocked(evidencePreview).mockResolvedValue([1, 2, 3]);
  const { unmount } = render(
    <InlineEvidence
      projectId="p1"
      sessionId="s1"
      draftId="draft-1"
      findingId={null}
      count={2}
      disabled={false}
      run={async (action) => {
        await action();
      }}
    />,
  );
  expect(evidencePreview).not.toHaveBeenCalled();
  fireEvent.click(
    screen.getByRole("button", { name: "View attached image 2" }),
  );
  expect(
    await screen.findByRole("img", { name: "Attached evidence 2" }),
  ).toBeTruthy();
  expect(evidencePreview).toHaveBeenCalledExactlyOnceWith(
    "p1",
    "s1",
    null,
    "draft-1",
    2,
  );
  unmount();
  expect(revoke).toHaveBeenCalledWith("blob:inline-preview");
});
