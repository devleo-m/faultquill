import { useEffect, useRef, useState } from "react";
import CaptureEditor from "./CaptureEditor";
import { BrandMark, Icon } from "./Icons";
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
  verifyAnchor,
} from "./native";

// Keep the existing native window sizes and behavior until FQM-002-B/C.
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

type ToastKind = "success" | "error";
interface Toast {
  message: string;
  kind: ToastKind;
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
  const captureRunning = useRef(false);

  useEffect(() => {
    getReportState()
      .then(setReport)
      .catch(() => {});
    verifyAnchor().catch(console.error);
  }, []);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (
        e.key === "Escape" &&
        menuOpen &&
        screen !== "capturing" &&
        screen !== "capture-editor"
      ) {
        setMenuOpen(false);
        resizeWindow(SIZE_BTN[0], SIZE_BTN[1])
          .then(() => verifyAnchor())
          .catch(console.error);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [menuOpen, screen]);

  function showToast(message: string, kind: ToastKind = "success") {
    if (toastTimer.current) clearTimeout(toastTimer.current);
    setToast({ message, kind });
    toastTimer.current = setTimeout(() => setToast(null), 4000);
  }

  function clearForm() {
    setTitle("");
    setText("");
    setCapturedImage(null);
    setError(null);
  }

  async function goToButton() {
    setMenuOpen(false);
    await resizeWindow(SIZE_BTN[0], SIZE_BTN[1]);
    await verifyAnchor().catch(console.error);
  }

  async function handleStart() {
    setBusy(true);
    try {
      const state = await startReport();
      setReport(state);
      setScreen("active");
      await goToButton();
    } catch (e) {
      showToast(String(e), "error");
    } finally {
      setBusy(false);
    }
  }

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
      clearForm();
      setCapturedImage(b64);
      setCapturePreview(null);
      setScreen("capture-form");
      await setCaptureFullscreen(false);
      // Wait for the compositor to complete the fullscreen exit before resizing.
      await new Promise<void>((r) => setTimeout(r, 200));
      await resizeWindow(SIZE_FORM[0], SIZE_FORM[1]);
      await verifyAnchor().catch(console.error);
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
      // Wait for the compositor to complete the fullscreen exit before resizing.
      await new Promise<void>((r) => setTimeout(r, 200));
      await resizeWindow(SIZE_BTN[0], SIZE_BTN[1]);
      await verifyAnchor().catch(console.error);
    } catch (e) {
      setError(String(e));
      setMenuOpen(true);
    } finally {
      captureRunning.current = false;
      setBusy(false);
    }
  }

  function handleWrite() {
    setMenuOpen(false);
    clearForm();
    setScreen("write-form");
    resizeWindow(SIZE_FORM[0], SIZE_FORM[1])
      .then(() => verifyAnchor())
      .catch(console.error);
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
      await goToButton();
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
    void goToButton();
  }

  async function handleFinalize() {
    setBusy(true);
    try {
      const saved = await saveReport();
      if (saved) {
        setReport({ active: false, item_count: 0 });
        setScreen("idle");
        await goToButton();
        showToast("Relatório salvo com sucesso");
      } else {
        await goToButton();
      }
    } catch (e) {
      showToast(String(e), "error");
      await goToButton();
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
      await goToButton();
      showToast("Relatório descartado");
    } catch (e) {
      showToast(String(e), "error");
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
          <div className="menu-wrap">
            {menuOpen && (
              <div className="menu" id="faultquill-actions">
                {!report.active ? (
                  <>
                    <button
                      className="menu-item accent"
                      onClick={handleStart}
                      disabled={busy}
                    >
                      <Icon name="play" /> Iniciar relatório
                    </button>
                    <div className="menu-divider" />
                    <button className="menu-item danger" onClick={handleQuit}>
                      <Icon name="power" /> Sair
                    </button>
                  </>
                ) : (
                  <>
                    <button
                      className="menu-item"
                      onClick={handleCapture}
                      disabled={busy}
                    >
                      <Icon name="camera" /> Print
                    </button>
                    <button
                      className="menu-item"
                      onClick={handleWrite}
                      disabled={busy}
                    >
                      <Icon name="pen" /> Escrever
                    </button>
                    <div className="menu-divider" />
                    <button
                      className="menu-item accent"
                      onClick={handleFinalize}
                      disabled={busy}
                    >
                      <Icon name="flag" /> Finalizar
                    </button>
                    <button
                      className="menu-item danger"
                      onClick={handleDiscard}
                      disabled={busy}
                    >
                      <Icon name="trash" /> Descartar
                    </button>
                  </>
                )}
              </div>
            )}
            <button
              className={`fab${report.active ? " fab-active" : ""}`}
              onClick={() => void toggleMenu()}
              disabled={busy || screen === "capturing"}
              aria-label="FaultQuill"
              aria-expanded={menuOpen}
              aria-controls={menuOpen ? "faultquill-actions" : undefined}
            >
              <BrandMark />
              {report.active && report.item_count > 0 && (
                <span className="fab-badge" aria-hidden="true">
                  {report.item_count > 999 ? "999+" : report.item_count}
                </span>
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
            {error && (
              <p className="error-msg" role="alert">
                {error}
              </p>
            )}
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
            {error && (
              <p className="error-msg" role="alert">
                {error}
              </p>
            )}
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
        <div
          className="toast"
          data-kind={toast.kind}
          role={toast.kind === "error" ? "alert" : "status"}
        >
          <Icon name={toast.kind === "error" ? "alert" : "check"} />
          <span>{toast.message}</span>
        </div>
      )}
    </>
  );

  async function toggleMenu() {
    if (busy) return;
    if (menuOpen) {
      setMenuOpen(false);
      await resizeWindow(SIZE_BTN[0], SIZE_BTN[1]);
      await verifyAnchor().catch(console.error);
    } else {
      setMenuOpen(true);
      const size = report.active ? SIZE_MENU_ACTIVE : SIZE_MENU_IDLE;
      await resizeWindow(size[0], size[1]);
      await verifyAnchor().catch(console.error);
    }
  }
}
