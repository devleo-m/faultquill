import { useEffect, useRef, useState } from "react";
import type { WorkspaceSnapshot } from "./native";
import {
  reviewSession,
  regenerateReport,
  openSessionFolder,
  evidencePreview,
  type Review,
} from "./reviewNative";

export default function SessionReview({
  data,
  disabled,
  run,
}: {
  data: WorkspaceSnapshot;
  disabled: boolean;
  run: (action: () => Promise<void>) => Promise<void>;
}) {
  const [selected, setSelected] = useState("");
  const [review, setReview] = useState<Review | null>(null);
  const [preview, setPreview] = useState<{ url: string; label: string } | null>(
    null,
  );
  const [notice, setNotice] = useState("");
  const urlRef = useRef<string | null>(null);
  const revision = useRef(0);
  const session =
    data.sessions.find((s) => s.id === selected) ?? data.sessions[0];
  const readOnly = data.project_issues.length > 0;
  function clearPreview() {
    if (urlRef.current) URL.revokeObjectURL(urlRef.current);
    urlRef.current = null;
    setPreview(null);
  }
  // All canonical mutations return a fresh workspace snapshot. Require a new
  // review after any such mutation; old previews must not survive it.
  useEffect(() => {
    revision.current += 1;
    setReview(null);
    setNotice("");
    if (urlRef.current) URL.revokeObjectURL(urlRef.current);
    urlRef.current = null;
    setPreview(null);
    return () => {
      revision.current += 1;
      if (urlRef.current) URL.revokeObjectURL(urlRef.current);
      urlRef.current = null;
    };
  }, [data]);
  if (!session) return null;
  function load(regenerate: boolean) {
    if (!session) return;
    clearPreview();
    setNotice("");
    const rev = revision.current;
    void run(async () => {
      const next = await (regenerate ? regenerateReport : reviewSession)(
        session.project_id,
        session.id,
      );
      if (rev === revision.current) setReview(next);
    });
  }
  function showImage(
    findingId: string | null,
    draftId: string | null,
    index: number,
  ) {
    if (!review || !session) return;
    clearPreview();
    const rev = revision.current;
    void run(async () => {
      const bytes = await evidencePreview(
        session.project_id,
        session.id,
        findingId,
        draftId,
        index,
      );
      if (rev !== revision.current) return;
      const url = URL.createObjectURL(
        new Blob([new Uint8Array(bytes)], { type: "image/png" }),
      );
      urlRef.current = url;
      setPreview({ url, label: `${findingId ?? "Draft"} evidence ${index}` });
    });
  }
  function evidenceButtons(
    count: number,
    fid: string | null,
    draftId: string | null,
  ) {
    return (
      <div className="workspace-actions">
        {Array.from({ length: count }, (_, i) => (
          <button
            className="secondary"
            type="button"
            key={i}
            disabled={disabled}
            onClick={() => showImage(fid, draftId, i + 1)}
          >
            Preview {fid ?? "draft"} image {i + 1}
          </button>
        ))}
      </div>
    );
  }
  return (
    <div
      className="workspace-history session-review"
      aria-label="Session review"
    >
      <h2>Session review &amp; report</h2>
      <label htmlFor="review-session">Review session</label>
      <select
        id="review-session"
        value={session.id}
        disabled={disabled}
        onChange={(e) => {
          revision.current += 1;
          setSelected(e.target.value);
          setReview(null);
          clearPreview();
          setNotice("");
        }}
      >
        {data.sessions.map((s) => (
          <option key={s.id} value={s.id}>
            {data.projects.find((p) => p.id === s.project_id)?.name} · {s.title}{" "}
            · {s.status} · {s.id.slice(0, 8)}
          </option>
        ))}
      </select>
      <div className="workspace-actions">
        <button
          className="secondary"
          type="button"
          disabled={disabled}
          onClick={() => load(false)}
        >
          Load session review
        </button>
        <button
          className="secondary"
          type="button"
          disabled={disabled || readOnly}
          onClick={() => load(true)}
        >
          Regenerate report
        </button>
        <button
          className="secondary"
          type="button"
          disabled={disabled}
          onClick={() => {
            setNotice("");
            void run(async () => {
              await openSessionFolder(session.project_id, session.id);
              setNotice("File manager launch requested.");
            });
          }}
        >
          Open session folder
        </button>
      </div>
      {notice && <p role="status">{notice}</p>}
      {review && (
        <>
          <p role="status">
            {review.report_current
              ? "REPORT.md is current."
              : "REPORT.md is missing, stale or unavailable."}
          </p>
          {review.report_warning && (
            <p className="muted">{review.report_warning}</p>
          )}
          <p>
            {review.findings.length} committed findings ·{" "}
            {review.session.status}
          </p>
          {review.findings.map((f) => (
            <div className="review-finding" key={f.id}>
              <strong>{f.id}</strong>
              <p className="review-text">{f.input.description}</p>
              {f.input.expected && (
                <p className="review-text">Expected: {f.input.expected}</p>
              )}
              {(f.input.category || f.input.severity) && (
                <p className="muted">
                  {[f.input.category, f.input.severity]
                    .filter(Boolean)
                    .join(" · ")}
                </p>
              )}
              {evidenceButtons(f.evidence_count, f.id, null)}
            </div>
          ))}
          {review.draft_count > 0 && review.draft_id && (
            <div>
              <h3>Pending draft (not in report)</h3>
              {evidenceButtons(review.draft_count, null, review.draft_id)}
            </div>
          )}
          {preview && (
            <div className="review-preview">
              <img src={preview.url} alt={preview.label} />
              <p className="muted">
                Thumbnail only. Original PNG is in the session folder.
              </p>
              <button
                type="button"
                className="secondary"
                onClick={clearPreview}
              >
                Close preview
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
