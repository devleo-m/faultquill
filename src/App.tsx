import { useEffect, useRef, useState } from "react";
import CaptureEditor from "./CaptureEditor";
import {
  type CapturePreview,
  type Rect,
  type ReportState,
  addItem,
  cancelReport,
  captureScreenshot,
  destroyWindow,
  discardCapture,
  finishCapture,
  getReportState,
  resizeWindow,
  saveReport,
  setCaptureFullscreen,
  startReport,
} from "./native";

// ── SVG Icons ─────────────────────────────────────────────────────────────

const IcoCamera = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z" />
    <circle cx="12" cy="13" r="4" />
  </svg>
);

const IcoPen = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <path d="M12 20h9" />
    <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z" />
  </svg>
);

const IcoFlag = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" />
    <line x1="4" y1="22" x2="4" y2="15" />
  </svg>
);

const IcoPlay = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <polygon points="5 3 19 12 5 21 5 3" />
  </svg>
);

const IcoX = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <line x1="18" y1="6" x2="6" y2="18" />
    <line x1="6" y1="6" x2="18" y2="18" />
  </svg>
);

const IcoTrash = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <polyline points="3 6 5 6 21 6" />
    <path d="M19 6l-1 14H6L5 6" />
    <path d="M10 11v6M14 11v6" />
    <path d="M9 6V4h6v2" />
  </svg>
);

// ── Window sizes (logical px) ──────────────────────────────────────────────
const SIZE_BTN = [76, 76] as const;
const SIZE_MENU_IDLE = [260, 136] as const;
const SIZE_MENU_ACTIVE = [260, 190] as const;
const SIZE_FORM = [324, 460] as const;

type Screen =
  | "idle"
  | "active"
  | "capturing"
  | "write-form"
  | "capture-form"
  | "capture-editor";

interface Toast {
  message: string;
  icon: string;
}

export default function App() {
  const [report, setReport] = useState<ReportState>({
    active: false,
    item_count: 0,
  });
  const [menuOpen, setMenuOpen] = useState(false);
  const [screen, setScreen] = useState<Screen>("idle");
  const [capturedImage, setCapturedImage] = useState<string | null>(null);
  const [capturePreview, setCapturePreview] = useState<CapturePreview | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const toastTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const closeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const suppressHover = useRef(false);
  const suppressTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const captureRunning = useRef(false);

  useEffect(() => {
    getReportState()
      .then(setReport)
      .catch(() => {});
  }, []);

  function showToast(message: string, icon = "✅") {
    if (toastTimer.current) clearTimeout(toastTimer.current);
    setToast({ message, icon });
    toastTimer.current = setTimeout(() => setToast(null), 4000);
  }

  function clearForm() {
    setTitle("");
    setText("");
    setCapturedImage(null);
    setError(null);
  }

  function goToButton() {
    setMenuOpen(false);
    resizeWindow(SIZE_BTN[0], SIZE_BTN[1]).catch(() => {});
    suppressHover.current = true;
    if (suppressTimer.current) clearTimeout(suppressTimer.current);
    suppressTimer.current = setTimeout(() => {
      suppressHover.current = false;
    }, 350);
  }

  function handleWidgetEnter() {
    if (suppressHover.current) return;
    if (closeTimer.current) {
      clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
    setMenuOpen(true);
    const size = report.active ? SIZE_MENU_ACTIVE : SIZE_MENU_IDLE;
    resizeWindow(size[0], size[1]).catch(() => {});
  }

  function handleWidgetLeave() {
    if (closeTimer.current) clearTimeout(closeTimer.current);
    closeTimer.current = setTimeout(() => {
      setMenuOpen(false);
      resizeWindow(SIZE_BTN[0], SIZE_BTN[1]).catch(() => {});
    }, 220);
  }

  async function handleStart() {
    setBusy(true);
    try {
      const state = await startReport();
      setReport(state);
      setScreen("active");
      goToButton();
    } catch (e) {
      showToast(String(e), "❌");
    } finally {
      setBusy(false);
    }
  }

  // Use one synchronous guard across all capture actions. A second click cannot
  // start another native acquisition before React commits the busy state.
  async function handleCapture() {
    if (captureRunning.current || busy || !report.active) return;
    captureRunning.current = true;
    setBusy(true);
    clearForm();
    setCapturePreview(null);
    setMenuOpen(false);
    setScreen("capturing");
    try {
      const preview = await captureScreenshot();
      await setCaptureFullscreen(true);
      setCapturePreview(preview);
      setScreen("capture-editor");
    } catch (e) {
      await discardCapture().catch(() => {});
      setCapturePreview(null);
      setScreen("active");
      setMenuOpen(true);
      setError(String(e));
      try {
        await setCaptureFullscreen(false);
        await resizeWindow(SIZE_MENU_ACTIVE[0], SIZE_MENU_ACTIVE[1]);
      } catch (restoreError) {
        setError(
          `${String(e)} — não foi possível restaurar o widget: ${String(restoreError)}`,
        );
      }
    } finally {
      captureRunning.current = false;
      setBusy(false);
    }
  }

  async function handleConfirmCapture(crop: Rect, marks: Rect[]) {
    if (captureRunning.current) return;
    captureRunning.current = true;
    setBusy(true);
    setError(null);
    try {
      const b64 = await finishCapture(crop, marks);
      // Clear before assigning the new image; the old implementation erased it.
      clearForm();
      setCapturedImage(b64);
      setCapturePreview(null);
      setScreen("capture-form");
      await setCaptureFullscreen(false);
      await resizeWindow(SIZE_FORM[0], SIZE_FORM[1]);
    } catch (e) {
      setError(String(e));
    } finally {
      captureRunning.current = false;
      setBusy(false);
    }
  }

  async function handleCancelCapture() {
    if (captureRunning.current) return;
    captureRunning.current = true;
    setBusy(true);
    setError(null);
    try {
      await discardCapture();
      setCapturePreview(null);
      setScreen("active");
      setMenuOpen(false);
      await setCaptureFullscreen(false);
      await resizeWindow(SIZE_BTN[0], SIZE_BTN[1]);
    } catch (e) {
      setError(String(e));
      setMenuOpen(true);
    } finally {
      captureRunning.current = false;
      setBusy(false);
    }
  }

  function handleWrite() {
    goToButton();
    clearForm();
    setScreen("write-form");
    resizeWindow(SIZE_FORM[0], SIZE_FORM[1]).catch(() => {});
  }

  async function handleSave() {
    if (busy) return;
    if (!title.trim() && !text.trim() && !capturedImage) {
      setError("Preencha ao menos o título ou o texto.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const state = await addItem(title, text, capturedImage ?? undefined);
      setReport(state);
      clearForm();
      setScreen("active");
      goToButton();
      showToast(`Item ${state.item_count} registrado`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  function handleCancelForm() {
    clearForm();
    void setCaptureFullscreen(false).catch(() => {});
    setScreen("active");
    goToButton();
  }

  async function handleFinalize() {
    setBusy(true);
    try {
      const saved = await saveReport();
      if (saved) {
        setReport({ active: false, item_count: 0 });
        setScreen("idle");
        goToButton();
        showToast("Relatório salvo com sucesso");
      } else {
        goToButton();
      }
    } catch (e) {
      showToast(String(e), "❌");
      goToButton();
    } finally {
      setBusy(false);
    }
  }

  async function handleDiscard() {
    setBusy(true);
    try {
      await cancelReport();
      setReport({ active: false, item_count: 0 });
      setScreen("idle");
      goToButton();
      showToast("Relatório descartado", "🗑️");
    } catch (e) {
      showToast(String(e), "❌");
    } finally {
      setBusy(false);
    }
  }

  async function handleQuit() {
    await destroyWindow();
  }

  const isFormScreen = screen === "write-form" || screen === "capture-form";

  return (
    <>
      {screen === "capture-editor" && capturePreview && (
        <CaptureEditor
          preview={capturePreview}
          busy={busy}
          error={error}
          onConfirm={(crop, marks) => void handleConfirmCapture(crop, marks)}
          onCancel={() => void handleCancelCapture()}
        />
      )}

      {!isFormScreen && screen !== "capture-editor" && (
        <div className="widget">
          <div
            className="menu-wrap"
            onMouseEnter={handleWidgetEnter}
            onMouseLeave={handleWidgetLeave}
          >
            {menuOpen && (
              <div className="menu">
                {!report.active ? (
                  <>
                    <button
                      className="menu-item accent"
                      onClick={handleStart}
                      disabled={busy}
                    >
                      <IcoPlay /> Iniciar relatório
                    </button>
                    <div className="menu-divider" />
                    <button className="menu-item danger" onClick={handleQuit}>
                      <IcoX /> Sair
                    </button>
                  </>
                ) : (
                  <>
                    <button
                      className="menu-item"
                      onClick={handleCapture}
                      disabled={busy}
                    >
                      <IcoCamera /> Print
                    </button>
                    <button
                      className="menu-item"
                      onClick={handleWrite}
                      disabled={busy}
                    >
                      <IcoPen /> Escrever
                    </button>
                    <div className="menu-divider" />
                    <button
                      className="menu-item accent"
                      onClick={handleFinalize}
                      disabled={busy}
                    >
                      <IcoFlag /> Finalizar
                    </button>
                    <button
                      className="menu-item danger"
                      onClick={handleDiscard}
                      disabled={busy}
                    >
                      <IcoTrash /> Descartar
                    </button>
                  </>
                )}
              </div>
            )}

            <button
              className={`fab${report.active ? " fab-active" : ""}`}
              onClick={toggleMenu}
              disabled={busy || screen === "capturing"}
              aria-label="FaultQuill"
            >
              <img src="/icons/64x64.png" alt="" />
              {report.active && report.item_count > 0 && (
                <span className="fab-badge">{report.item_count}</span>
              )}
            </button>
          </div>
          {error && (
            <p className="error-msg" role="alert">
              {error}
            </p>
          )}
        </div>
      )}

      {screen === "write-form" && (
        <div className="form-root">
          <div className="form-card">
            <h2>Escrever</h2>
            <label>
              Título
              <input
                autoFocus
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="Título da observação"
                maxLength={200}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleSave();
                }}
              />
            </label>
            <label>
              Texto
              <textarea
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="Descreva o que observou…"
                maxLength={2000}
                rows={5}
              />
            </label>
            {error && <p className="error-msg">{error}</p>}
            <div className="form-actions">
              <button
                className="btn btn-ghost"
                onClick={handleCancelForm}
                disabled={busy}
              >
                Cancelar
              </button>
              <button
                className="btn btn-primary"
                onClick={handleSave}
                disabled={busy}
              >
                {busy ? "Salvando…" : "Salvar"}
              </button>
            </div>
          </div>
        </div>
      )}

      {screen === "capture-form" && capturedImage && (
        <div className="form-root">
          <div className="form-card">
            <h2>Print</h2>
            <img
              className="preview-img"
              src={`data:image/png;base64,${capturedImage}`}
              alt="Captura"
            />
            <label>
              Título
              <input
                autoFocus
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="Título da evidência"
                maxLength={200}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleSave();
                }}
              />
            </label>
            <label>
              Texto
              <textarea
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="O que acontece aqui?"
                maxLength={2000}
                rows={3}
              />
            </label>
            {error && <p className="error-msg">{error}</p>}
            <div className="form-actions">
              <button
                className="btn btn-ghost"
                onClick={handleCancelForm}
                disabled={busy}
              >
                Cancelar
              </button>
              <button
                className="btn btn-primary"
                onClick={handleSave}
                disabled={busy}
              >
                {busy ? "Salvando…" : "Salvar"}
              </button>
            </div>
          </div>
        </div>
      )}

      {toast && (
        <div className="toast">
          <span className="toast-icon">{toast.icon}</span>
          {toast.message}
        </div>
      )}
    </>
  );

  function toggleMenu() {
    if (menuOpen) {
      setMenuOpen(false);
      resizeWindow(SIZE_BTN[0], SIZE_BTN[1]).catch(() => {});
    } else {
      setMenuOpen(true);
      const size = report.active ? SIZE_MENU_ACTIVE : SIZE_MENU_IDLE;
      resizeWindow(size[0], size[1]).catch(() => {});
    }
  }
}
