import { useEffect, useRef, useState } from "react";
import { evidencePreview } from "./reviewNative";

type Props = {
  projectId: string;
  sessionId: string;
  draftId: string | null;
  findingId: string | null;
  count: number;
  disabled: boolean;
  run: (action: () => Promise<void>) => Promise<void>;
};

// Parent keys this component by session/draft identity and evidence count.
// An old request must never install a preview after unmount.
export default function InlineEvidence({
  projectId,
  sessionId,
  draftId,
  findingId,
  count,
  disabled,
  run,
}: Props) {
  const [preview, setPreview] = useState<{ url: string; index: number } | null>(
    null,
  );
  const urlRef = useRef<string | null>(null);
  const generation = useRef(0);
  useEffect(
    () => () => {
      generation.current += 1;
      if (urlRef.current) URL.revokeObjectURL(urlRef.current);
      urlRef.current = null;
    },
    [],
  );
  function clear() {
    generation.current += 1;
    if (urlRef.current) URL.revokeObjectURL(urlRef.current);
    urlRef.current = null;
    setPreview(null);
  }
  function show(index: number) {
    if (disabled || (draftId === null && findingId === null)) return;
    clear();
    const current = generation.current;
    void run(async () => {
      const bytes = await evidencePreview(
        projectId,
        sessionId,
        findingId,
        draftId,
        index,
      );
      if (current !== generation.current) return;
      const url = URL.createObjectURL(
        new Blob([new Uint8Array(bytes)], { type: "image/png" }),
      );
      urlRef.current = url;
      setPreview({ url, index });
    });
  }
  return (
    <section aria-label="Finding evidence preview" className="inline-evidence">
      <h3>Evidence</h3>
      <div className="workspace-actions">
        {Array.from({ length: count }, (_, i) => (
          <button
            key={i}
            type="button"
            className="secondary"
            disabled={disabled}
            onClick={() => show(i + 1)}
          >
            View attached image {i + 1}
          </button>
        ))}
      </div>
      {preview && (
        <div className="review-preview">
          <img src={preview.url} alt={`Attached evidence ${preview.index}`} />
          <p className="muted">
            Preview only. Original PNG remains unchanged in the session folder.
          </p>
          <button type="button" className="secondary" onClick={clear}>
            Close attached preview
          </button>
        </div>
      )}
    </section>
  );
}
