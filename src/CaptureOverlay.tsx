import { useEffect, useRef, useState } from "react";
import type { CapturePreview, Rect } from "./native";
import { discardCapture, finishCapture, getCapturePreview } from "./native";
import CaptureEditor from "./CaptureEditor";

export default function CaptureOverlay() {
  const [preview, setPreview] = useState<CapturePreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const operation = useRef(false);
  const request = useRef<Promise<CapturePreview> | null>(null);

  useEffect(() => {
    let alive = true;
    request.current ??= getCapturePreview();
    void request.current.then(
      (value) => {
        if (alive) setPreview(value);
      },
      (reason: unknown) => {
        if (alive) setError(String(reason));
      },
    );
    return () => {
      alive = false;
    };
  }, []);

  async function complete(action: () => Promise<void>) {
    if (operation.current) return;
    operation.current = true;
    setBusy(true);
    setError(null);
    try {
      await action();
      // Success: Rust closes the overlay. Freeze controls until destruction.
    } catch (e) {
      // Failure: remain recoverable, including a second cancel attempt.
      setError(String(e));
      operation.current = false;
      setBusy(false);
    }
  }

  function cancel() {
    void complete(discardCapture);
  }
  function confirm(crop: Rect, marks: Rect[]) {
    void complete(() => finishCapture(crop, marks));
  }

  useEffect(() => {
    if (preview) return; // CaptureEditor owns Escape after preview arrives.
    function key(event: KeyboardEvent) {
      if (event.key === "Escape" && !operation.current) {
        event.preventDefault();
        cancel();
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [preview]);

  if (!preview) {
    return (
      <section
        className="capture-loading"
        aria-label="Preparando captura"
        aria-busy={!error || busy}
      >
        {error ? (
          <p className="error-msg" role="alert">
            {error}
          </p>
        ) : (
          <p>Preparando captura…</p>
        )}
        <button
          type="button"
          className="btn btn-ghost"
          disabled={busy}
          onClick={cancel}
        >
          Cancelar
        </button>
      </section>
    );
  }
  return (
    <CaptureEditor
      preview={preview}
      busy={busy}
      error={error}
      onConfirm={confirm}
      onCancel={cancel}
    />
  );
}
