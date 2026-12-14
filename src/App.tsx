import { useEffect, useRef, useState } from "react";
import {
  ReportState,
  addItem,
  captureScreenshot,
  destroyWindow,
  getReportState,
  resizeWindow,
  saveReport,
  startDragging,
  startReport,
} from "./native";

// ── SVG Icons ─────────────────────────────────────────────────────────────

const IcoCamera = () => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z" />
    <circle cx="12" cy="13" r="4" />
  </svg>
);

const IcoPen = () => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M12 20h9" />
    <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z" />
  </svg>
);

const IcoFlag = () => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" />
    <line x1="4" y1="22" x2="4" y2="15" />
  </svg>
);

const IcoPlay = () => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <polygon points="5 3 19 12 5 21 5 3" />
  </svg>
);

const IcoX = () => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" />
  </svg>
);

// ── Window sizes (logical px) ──────────────────────────────────────────────
const SIZE_BTN   = [76, 76]  as const;
const SIZE_MENU_IDLE   = [260, 136] as const;
const SIZE_MENU_ACTIVE = [260, 158] as const;
const SIZE_FORM  = [324, 460] as const;

type Screen = "idle" | "active" | "capturing" | "write-form" | "capture-form";

interface Toast { message: string; icon: string; }

export default function App() {
  const [report, setReport] = useState<ReportState>({ active: false, item_count: 0 });
  const [menuOpen, setMenuOpen] = useState(false);
  const [screen, setScreen] = useState<Screen>("idle");
  const [capturedImage, setCapturedImage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const toastTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    getReportState().then(setReport).catch(() => {});
  }, []);

  function showToast(message: string, icon = "✅") {
    if (toastTimer.current) clearTimeout(toastTimer.current);
    setToast({ message, icon });
    toastTimer.current = setTimeout(() => setToast(null), 3000);
  }

  function clearForm() {
    setTitle(""); setText(""); setCapturedImage(null); setError(null);
  }

  function goToButton() {
    setMenuOpen(false);
    resizeWindow(SIZE_BTN[0], SIZE_BTN[1]).catch(() => {});
  }

  function openMenu(active: boolean) {
    setMenuOpen(true);
    const size = active ? SIZE_MENU_ACTIVE : SIZE_MENU_IDLE;
    resizeWindow(size[0], size[1]).catch(() => {});
  }

  function toggleMenu() {
    if (screen !== "idle" && screen !== "active") return;
    setError(null);
    if (menuOpen) {
      goToButton();
    } else {
      openMenu(report.active);
    }
  }

  async function handleStart() {
    setBusy(true);
    try {
      const state = await startReport();
      setReport(state);
      setScreen("active");
      goToButton();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function handleCapture() {
    setMenuOpen(false);
    setScreen("capturing");
    setError(null);
    resizeWindow(SIZE_BTN[0], SIZE_BTN[1]).catch(() => {});
    try {
      const b64 = await captureScreenshot();
      if (b64 === null) {
        setScreen("active");
        return;
      }
      setCapturedImage(b64);
      clearForm();
      setScreen("capture-form");
      resizeWindow(SIZE_FORM[0], SIZE_FORM[1]).catch(() => {});
    } catch (e) {
      setError(String(e));
      setScreen("active");
    }
  }

  function handleWrite() {
    setMenuOpen(false);
    clearForm();
    setScreen("write-form");
    resizeWindow(SIZE_FORM[0], SIZE_FORM[1]).catch(() => {});
  }

  async function handleSave() {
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
    setScreen("active");
    clearForm();
    goToButton();
  }

  async function handleFinalize() {
    setBusy(true);
    setError(null);
    try {
      const saved = await saveReport();
      if (saved) {
        setReport({ active: false, item_count: 0 });
        setScreen("idle");
        goToButton();
        showToast("Relatório salvo com sucesso");
      } else {
        // User cancelled the dialog — keep report active
        setMenuOpen(false);
        goToButton();
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function handleQuit() {
    await destroyWindow();
  }

  function handleDragStart(e: React.MouseEvent) {
    e.preventDefault();
    startDragging().catch(() => {});
  }

  const isFormScreen = screen === "write-form" || screen === "capture-form";

  return (
    <>
      {!isFormScreen && (
        <div className="widget">
          <div className="menu-wrap">
            {menuOpen && (
              <div className="menu">
                {!report.active ? (
                  <>
                    <button className="menu-item accent" onClick={handleStart} disabled={busy}>
                      <IcoPlay /> Iniciar relatório
                    </button>
                    <div className="menu-divider" />
                    <button className="menu-item danger" onClick={handleQuit}>
                      <IcoX /> Sair
                    </button>
                  </>
                ) : (
                  <>
                    <button className="menu-item" onClick={handleCapture} disabled={busy}>
                      <IcoCamera /> Print
                    </button>
                    <button className="menu-item" onClick={handleWrite} disabled={busy}>
                      <IcoPen /> Escrever
                    </button>
                    <div className="menu-divider" />
                    <button className="menu-item accent" onClick={handleFinalize} disabled={busy}>
                      <IcoFlag /> Finalizar
                    </button>
                  </>
                )}
                {error && <p className="error-msg">{error}</p>}
              </div>
            )}

            <button
              className="fab"
              onClick={toggleMenu}
              onMouseDown={handleDragStart}
              aria-label="FaultQuill"
            >
              <img src="/icons/64x64.png" alt="" />
              {report.active && report.item_count > 0 && (
                <span className="fab-badge">{report.item_count}</span>
              )}
            </button>
          </div>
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
                onKeyDown={(e) => { if (e.key === "Enter") handleSave(); }}
              />
            </label>
            <label>
              Texto
              <textarea
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="Descreva o que observou…"
                rows={5}
              />
            </label>
            {error && <p className="error-msg">{error}</p>}
            <div className="form-actions">
              <button className="btn btn-ghost" onClick={handleCancelForm} disabled={busy}>Cancelar</button>
              <button className="btn btn-primary" onClick={handleSave} disabled={busy}>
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
            <img className="preview-img" src={`data:image/png;base64,${capturedImage}`} alt="Captura" />
            <label>
              Título
              <input
                autoFocus
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="Título da evidência"
                onKeyDown={(e) => { if (e.key === "Enter") handleSave(); }}
              />
            </label>
            <label>
              Texto
              <textarea
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="O que acontece aqui?"
                rows={3}
              />
            </label>
            {error && <p className="error-msg">{error}</p>}
            <div className="form-actions">
              <button className="btn btn-ghost" onClick={handleCancelForm} disabled={busy}>Cancelar</button>
              <button className="btn btn-primary" onClick={handleSave} disabled={busy}>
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
}
