import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "./Icons";
import ObservationForm from "./ObservationForm";
import {
  type PanelKind,
  type ReportState,
  type WidgetStatus,
  addItem,
  captureScreenshot,
  getReportState,
  hidePanel,
  publishWidget,
  quitShell,
  saveReport,
  showPanel,
  startReport,
} from "./native";

type View = "button" | "menu" | "capturing" | "write" | "capture" | "notice";
type Notice = { kind: "success" | "error"; message: string };

export default function App() {
  const [report, setReport] = useState<ReportState>({
    active: false,
    item_count: 0,
  });
  const [ready, setReady] = useState(false);
  const [listenerReady, setListenerReady] = useState(false);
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
  const actionRef = useRef<() => void>(() => {});
  const publishQueue = useRef<Promise<void>>(Promise.resolve());
  // Tracks the current view without stale-closure issues inside run()'s catch.
  // Updated synchronously before flushSync so the catch block sees the
  // committed view even when React hasn't re-rendered the outer closure yet.
  const viewRef = useRef<View>("button");

  // Exactly one action may use the native report/capture API at a time.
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
      if (viewRef.current === "write" || viewRef.current === "capture")
        setError(String(e));
      else await showNotice("error", String(e));
    } finally {
      lock.current = false;
      if (mounted.current) setBusy(false);
    }
  }

  // Render new content then show the panel — prevents flash of stale content.
  async function present(
    next: View,
    kind: PanelKind,
    prepare?: () => void,
  ): Promise<void> {
    viewRef.current = next;
    flushSync(() => {
      prepare?.();
      setView(next);
    });
    await showPanel(kind);
  }

  function clearForm() {
    setTitle("");
    setText("");
    setImage(null);
    setError(null);
  }

  async function button() {
    await hidePanel();
    setNotice(null);
    setError(null);
    setView("button");
  }

  async function showNotice(kind: Notice["kind"], message: string) {
    const panelKind: PanelKind = kind === "error" ? "error" : "success";
    try {
      await present("notice", panelKind, () => {
        setError(null);
        setNotice({ kind, message });
      });
    } catch (e) {
      console.error("Falha ao exibir notificação:", e);
      setError(`Não foi possível ajustar a janela: ${String(e)}`);
    }
  }

  // Initial load — fetch report state and mark ready.
  useEffect(() => {
    mounted.current = true;
    const token = ++generation.current;
    void (async () => {
      try {
        initialRequest.current ??= getReportState();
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

  // Listen for toggle requests forwarded from the widget window.
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    void listen("fq:widget-toggle", () => actionRef.current())
      .then((stop) => {
        if (!alive) {
          stop();
          return;
        }
        off = stop;
        setListenerReady(true);
      })
      .catch((e) => {
        if (alive) void showNotice("error", String(e));
      });
    return () => {
      alive = false;
      off?.();
    };
  }, []);

  // Keep actionRef pointing at the current toggleMenu closure.
  useEffect(() => {
    actionRef.current = toggleMenu;
  });

  // Publish widget status whenever observable state changes.
  useEffect(() => {
    let alive = true;
    const status: WidgetStatus = {
      ready: ready && listenerReady,
      active: report.active,
      item_count: report.item_count,
      busy,
      menu_open: view === "menu",
    };
    publishQueue.current = publishQueue.current
      .then(() => {
        if (alive) return publishWidget(status);
      })
      .catch(console.error);
    return () => {
      alive = false;
    };
  }, [ready, listenerReady, report, busy, view]);

  // Success notice auto-dismisses after 2500ms.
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

  function toggleMenu() {
    // Ignore toggle while form/notice/capture in progress — do not lose data.
    if (
      !ready ||
      view === "capturing" ||
      view === "write" ||
      view === "capture" ||
      view === "notice"
    )
      return;
    void run(async () => {
      if (view === "menu") {
        await button();
        return;
      }
      setError(null);
      setNotice(null);
      try {
        await present("menu", report.active ? "active_menu" : "idle_menu");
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
        await present("write", "form");
      } catch (e) {
        await showNotice("error", String(e));
      }
    });
  }

  function capture() {
    if (!report.active) return;
    void run(async () => {
      clearForm();
      // Hide panel before capture; Rust's CaptureVisibility also hides it,
      // but calling hidePanel first keeps the JS state consistent.
      setView("capturing");
      await hidePanel();
      let result: string | null;
      try {
        result = await captureScreenshot();
      } catch (e) {
        await showNotice("error", `Não foi possível capturar: ${String(e)}`);
        return;
      }
      if (result === null) {
        await button();
        return;
      }
      // Commit image to DOM then show the panel to avoid flash of stale content.
      await present("capture", "form", () => setImage(result));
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
        await quitShell();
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
    <div className="panel-root">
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
      {view !== "notice" && error && (
        <p className="error-msg" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
