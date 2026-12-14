import { useEffect, useRef, useState } from "react";
import type { CapturePreview, Rect } from "./native";
import { discardCapture, finishCapture, getCapturePreview } from "./native";
import CaptureEditor from "./CaptureEditor";

export default function CaptureOverlay() {
  const [preview, setPreview] = useState<CapturePreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const loaded = useRef(false);

  useEffect(() => {
    // Guard against StrictMode double-invocation.
    if (loaded.current) return;
    loaded.current = true;
    getCapturePreview()
      .then(setPreview)
      .catch((e: unknown) => setError(String(e)));
  }, []);

  async function handleConfirm(crop: Rect, marks: Rect[]) {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await finishCapture(crop, marks);
      // On success the backend delivers the result via its channel and then
      // destroys this window. Stay frozen (don't setBusy(false)) so the user
      // cannot interact while the window is closing.
    } catch (e: unknown) {
      // Geometry error: show it and let the user adjust or cancel.
      setError(String(e));
      setBusy(false);
    }
  }

  async function handleCancel() {
    if (busy) return;
    setBusy(true);
    try {
      await discardCapture();
    } catch {
      // Even on IPC error, the backend should clear state.
    }
    // Backend destroys this window after receiving None on the channel.
  }

  if (!preview) {
    return (
      <div
        className="capture-editor"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          flexDirection: "column",
          gap: "16px",
        }}
        aria-busy={!error}
      >
        {error && (
          <>
            <p className="error-msg" role="alert">
              {error}
            </p>
            <button type="button" onClick={() => void handleCancel()}>
              Cancelar
            </button>
          </>
        )}
      </div>
    );
  }

  return (
    <CaptureEditor
      preview={preview}
      busy={busy}
      error={error}
      onConfirm={(crop, marks) => void handleConfirm(crop, marks)}
      onCancel={() => void handleCancel()}
    />
  );
}
