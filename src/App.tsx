import { useEffect, useRef, useState } from "react";
import { BrandMark, Icon } from "./Icons";
import ObservationForm from "./ObservationForm";
import {
  type ReportState,
  addItem,
  captureScreenshot,
  destroyWindow,
  getReportState,
  resizeWindow,
  saveReport,
  startReport,
  verifyAnchor,
} from "./native";

const SIZE = {
  button: [76, 76],
  idleMenu: [260, 136],
  activeMenu: [260, 158],
  form: [324, 460],
  success: [324, 112],
  error: [324, 200],
} as const;

type View = "button" | "menu" | "capturing" | "write" | "capture" | "notice";
type Notice = { kind: "success" | "error"; message: string };

export default function App() {
  const [report, setReport] = useState<ReportState>({
    active: false,
    item_count: 0,
  });
  const [ready, setReady] = useState(false);
  const [view, setView] = useState<View>("button");
  const [busy, setBusy] = useState(false);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [image, setImage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const lock = useRef(false);
  const mounted = useRef(false);
  const generation = useRef(0);
  const initialRequest = useRef<Promise<ReportState> | null>(null);
  const fab = useRef<HTMLButtonElement>(null);

  // Exactly one action may resize or use the native report/capture API at a time.
  // A ref guards even before React commits the disabled state.
  async function run(action: () => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    try {
      await action();
    } catch (e) {
      // Unexpected failures must not become unhandled promise rejections.
      console.error("FaultQuill:", e);
      if (view === "write" || view === "capture") setError(String(e));
      else await showNotice("error", String(e));
    } finally {
      lock.current = false;
      if (mounted.current) setBusy(false);
    }
  }

  async function size(target: readonly [number, number]) {
    await resizeWindow(target[0], target[1]);
    await verifyAnchor();
  }

  function clearForm() {
    setTitle("");
    setText("");
    setImage(null);
    setError(null);
  }

  async function button() {
    await size(SIZE.button);
    setNotice(null);
    setError(null);
    setView("button");
  }

  async function showNotice(kind: Notice["kind"], message: string) {
    setError(null);
    setNotice({ kind, message });
    setView("notice");
    // If resizing fails, keep the notice in the DOM and report the error;
    // never retry an already committed native save.
    try {
      await size(kind === "error" ? SIZE.error : SIZE.success);
    } catch (e) {
      console.error("Falha ao dimensionar notificação:", e);
      setError(`Não foi possível ajustar a janela: ${String(e)}`);
    }
  }

  useEffect(() => {
    mounted.current = true;
    const token = ++generation.current;
    void (async () => {
      try {
        initialRequest.current ??= (async () => {
          const state = await getReportState();
          await verifyAnchor();
          return state;
        })();
        const state = await initialRequest.current;
        if (!mounted.current || generation.current !== token) return;
        setReport(state);
        setReady(true);
      } catch (e) {
        if (!mounted.current || generation.current !== token) return;
        await showNotice("error", `Não foi possível inicializar: ${String(e)}`);
      }
    })();
    return () => {
      mounted.current = false;
      generation.current++;
    };
  }, []);

  // The only timer is notification lifetime; no timers manage menu/capture.
  useEffect(() => {
    if (view !== "notice" || notice?.kind !== "success" || busy || error)
      return;
    const timer = setTimeout(() => {
      void run(button);
    }, 2500);
    return () => clearTimeout(timer);
  }, [view, notice, busy, error]);

  function closeMenu() {
    void run(button);
  }
  function cancelForm() {
    void run(async () => {
      await button();
      clearForm();
    });
  }

  useEffect(() => {
    function key(event: KeyboardEvent) {
      if (event.key !== "Escape" || lock.current || !ready) return;
      if (view === "menu" || view === "notice") {
        event.preventDefault();
        closeMenu();
      } else if (view === "write" || view === "capture") {
        event.preventDefault();
        cancelForm();
      }
    }
    function blur() {
      if (view === "menu" && !lock.current) closeMenu();
    }
    window.addEventListener("keydown", key);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("blur", blur);
    };
  }, [view, ready]);

  useEffect(() => {
    if (view === "button" && !busy && ready) {
      // Restore focus only within an already focused native window.
      if (document.hasFocus()) fab.current?.focus({ preventScroll: true });
    }
  }, [view, busy, ready]);

  function toggleMenu() {
    if (!ready || view === "capturing") return;
    void run(async () => {
      if (view === "menu") {
        await button();
        return;
      }
      setError(null);
      setNotice(null);
      try {
        await size(report.active ? SIZE.activeMenu : SIZE.idleMenu);
        setView("menu");
      } catch (e) {
        await showNotice(
          "error",
          `Não foi possível abrir o menu: ${String(e)}`,
        );
      }
    });
  }

  function start() {
    void run(async () => {
      try {
        const state = await startReport();
        setReport(state);
        await button();
      } catch (e) {
        await showNotice("error", String(e));
      }
    });
  }

  function write() {
    void run(async () => {
      clearForm();
      try {
        await size(SIZE.form);
        setView("write");
      } catch (e) {
        await showNotice("error", String(e));
      }
    });
  }

  function capture() {
    if (!report.active) return;
    void run(async () => {
      clearForm();
      setView("capturing");
      let result: string | null;
      try {
        // Rust owns overlay creation/teardown. No resize or anchor while pending.
        result = await captureScreenshot();
      } catch (e) {
        await showNotice("error", `Não foi possível capturar: ${String(e)}`);
        return;
      }
      if (result === null) {
        try {
          await button();
        } catch (e) {
          await showNotice("error", String(e));
        }
        return;
      }
      // Preserve confirmed PNG even if the native form resize fails.
      setImage(result);
      setView("capture");
      try {
        await size(SIZE.form);
      } catch (e) {
        setError(`Não foi possível ajustar o formulário: ${String(e)}`);
      }
    });
  }

  function save() {
    if (!title.trim() && !text.trim() && !image) return;
    void run(async () => {
      setError(null);
      let state: ReportState;
      try {
        state = await addItem(title, text, image ?? undefined);
      } catch (e) {
        setError(String(e));
        return;
      }
      // Commit succeeded: never retry addItem due to later geometry failure.
      setReport(state);
      clearForm();
      await showNotice("success", "Observação registrada");
    });
  }

  function finalize() {
    void run(async () => {
      let saved: boolean;
      try {
        saved = await saveReport();
      } catch (e) {
        await showNotice("error", String(e));
        return;
      }
      if (!saved) {
        await button();
        return;
      }
      setReport({ active: false, item_count: 0 });
      await showNotice("success", "Relatório ZIP salvo");
    });
  }

  function quit() {
    void run(async () => {
      try {
        await destroyWindow();
      } catch (e) {
        await showNotice("error", String(e));
      }
    });
  }

  function retryInitialisation() {
    void run(async () => {
      try {
        setReport(await getReportState());
        await button();
        setReady(true);
      } catch (e) {
        await showNotice("error", String(e));
      }
    });
  }

  if (view === "write" || view === "capture") {
    return (
      <ObservationForm
        image={image}
        title={title}
        text={text}
        busy={busy}
        error={error}
        onTitle={setTitle}
        onText={setText}
        onSave={save}
        onCancel={cancelForm}
      />
    );
  }

  return (
    <div
      className="widget"
      onClick={(event) => {
        if (view === "menu" && event.target === event.currentTarget)
          closeMenu();
      }}
    >
      <div className="menu-wrap">
        {view === "menu" && (
          <div className="menu" id="faultquill-actions">
            {!report.active ? (
              <>
                <button
                  type="button"
                  className="menu-item accent"
                  disabled={busy}
                  onClick={start}
                >
                  <Icon name="play" /> Iniciar relatório
                </button>
                <div className="menu-divider" />
                <button
                  type="button"
                  className="menu-item"
                  disabled={busy}
                  onClick={quit}
                >
                  <Icon name="power" /> Sair
                </button>
              </>
            ) : (
              <>
                <button
                  type="button"
                  className="menu-item"
                  disabled={busy}
                  onClick={capture}
                >
                  <Icon name="camera" /> Print
                </button>
                <button
                  type="button"
                  className="menu-item"
                  disabled={busy}
                  onClick={write}
                >
                  <Icon name="pen" /> Escrever
                </button>
                <div className="menu-divider" />
                <button
                  type="button"
                  className="menu-item accent"
                  disabled={busy}
                  onClick={finalize}
                >
                  <Icon name="flag" /> Finalizar
                </button>
              </>
            )}
          </div>
        )}
        {view === "notice" && notice && (
          <div
            className="fq-notice"
            data-kind={notice.kind}
            role={notice.kind === "error" ? "alert" : "status"}
          >
            <Icon name={notice.kind === "error" ? "alert" : "check"} />
            <div className="notice-content">
              <p>{notice.message}</p>
              {!ready && (
                <button
                  type="button"
                  className="btn btn-ghost"
                  disabled={busy}
                  onClick={retryInitialisation}
                >
                  Tentar novamente
                </button>
              )}
              {error && <p className="notice-detail">{error}</p>}
            </div>
            {ready && (
              <button
                type="button"
                className="icon-button"
                aria-label="Dispensar notificação"
                disabled={busy}
                onClick={closeMenu}
              >
                <Icon name="close" />
              </button>
            )}
          </div>
        )}
        <button
          ref={fab}
          type="button"
          className={`fab${report.active ? " fab-active" : ""}`}
          onClick={toggleMenu}
          disabled={!ready || busy || view === "capturing"}
          aria-label="FaultQuill"
          aria-expanded={view === "menu"}
          aria-controls={view === "menu" ? "faultquill-actions" : undefined}
        >
          <BrandMark />
          {report.active && report.item_count > 0 && (
            <span className="fab-badge" aria-hidden="true">
              {report.item_count > 999 ? "999+" : report.item_count}
            </span>
          )}
        </button>
      </div>
      {view !== "notice" && error && (
        <p className="error-msg" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
