import { useCallback, useEffect, useRef, useState } from "react";
import { saveDraftText, type FindingInput } from "./native";

interface Pending {
  sessionId: string;
  draftId: string;
  input: FindingInput;
}
export type DraftStatus = "idle" | "pending" | "saving" | "saved" | "error";

// A single ordered queue prevents older edits from overwriting newer ones.
export function useDraftAutosave() {
  const pending = useRef<Pending | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const tail = useRef<Promise<void>>(Promise.resolve());
  const [status, setStatus] = useState<DraftStatus>("idle");
  const clearTimer = useCallback(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  }, []);
  const flush = useCallback(async () => {
    clearTimer();
    // Read the current pending record only once prior writes have settled.
    const job = tail.current
      .catch(() => undefined)
      .then(async () => {
        const item = pending.current;
        if (!item) return;
        setStatus("saving");
        try {
          await saveDraftText(item.sessionId, item.draftId, item.input);
          if (pending.current === item) {
            pending.current = null;
            setStatus("saved");
          } else setStatus("pending");
        } catch (err) {
          setStatus("error");
          throw err;
        }
      });
    tail.current = job;
    await job;
  }, [clearTimer]);
  const schedule = useCallback(
    (sessionId: string, draftId: string, input: FindingInput) => {
      pending.current = { sessionId, draftId, input };
      setStatus("pending");
      clearTimer();
      timer.current = setTimeout(() => {
        void flush().catch(() => undefined);
      }, 500);
    },
    [clearTimer, flush],
  );
  // Used only before explicit discard/reload. Wait for existing writes without
  // forcing invalid text to persist. Reload keeps the pending buffer on failure.
  const pause = useCallback(async () => {
    clearTimer();
    await tail.current.catch(() => undefined);
  }, [clearTimer]);
  const reset = useCallback(() => {
    clearTimer();
    pending.current = null;
    setStatus("idle");
  }, [clearTimer]);
  const reconcile = useCallback(
    (sessionId: string | undefined, draftId: string | null | undefined) => {
      const item = pending.current;
      if (item && (item.sessionId !== sessionId || item.draftId !== draftId)) {
        // The old draft was published, discarded, or replaced. Never replay stale
        // edits into a different draft. Preserve the in-memory form until reload.
        reset();
      }
    },
    [reset],
  );
  const pendingInput = useCallback(
    (sessionId: string | undefined, draftId: string | null | undefined) => {
      const item = pending.current;
      return item && item.sessionId === sessionId && item.draftId === draftId
        ? item.input
        : null;
    },
    [],
  );
  useEffect(() => clearTimer, [clearTimer]);
  return { schedule, flush, pause, reset, reconcile, pendingInput, status };
}
