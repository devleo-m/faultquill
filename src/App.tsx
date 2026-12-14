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
  pointerInMenu,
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
  const actionRef = useRef<(focus: boolean) => void>(() => {});
  const publishQueue = useRef<Promise<void>>(Promise.resolve());
  const viewRef = useRef<View>("button");
  const reportRef = useRef(report);

  // Exactly one action may use the native report/capture API at a time.
  async function run(action: () => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    try {
      await action();
    } catch (e) {
      console.error("FaultQuill:", e);
      if (viewRef.current === "write" || viewRef.current === "capture")
        setError(String(e));
      else await showNotice("error", String(e));
    } finally {
      lock.current = false;
      if (mounted.current) setBusy(false);
    }
  }

  function setCurrentView(v: View) {
    viewRef.current = v;
    setView(v);
  }

  // Render new content then show the panel — prevents flash of stale content.
  // Focus defaults to true for form kinds, false for menu/notice.
  async function present(
    next: View,
    kind: PanelKind,
    prepare?: () => void,
    focus = kind === "form",
  ): Promise<void> {
    viewRef.current = next;
    flushSync(() => {
      prepare?.();
      setView(next);
    });
    await showPanel(kind, focus);
  }

  function clearForm() {
    setTitle("");
    setText("");
    setImage(null);
    setError(null);
  }

  // Keep the operation locked until the native panel is actually hidden.
  async function button() {
    await hidePanel();
    setNotice(null);
    setError(null);
    setCurrentView("button");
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

  useEffect(() => {
    mounted.current = true;
    const token = ++generation.current;
    void (async () => {
      try {
        initialRequest.current ??= getReportState();
        const state = await initialRequest.current;
        if (!mounted.current || generation.current !== token) return;
        setReport(state);
        reportRef.current = state;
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

  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    void listen<boolean>("fq:widget-open", (event) =>
      actionRef.current(event.payload),
    )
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

  useEffect(() => {
    actionRef.current = openMenu;
  });

  useEffect(() => {
    reportRef.current = report;
  }, [report]);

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

  // Start the full 2500ms lifetime only after native showPanel has completed.
  // Starting while busy can lose the timeout permanently if run() rejects it.
  useEffect(() => {
    if (view !== "notice" || notice?.kind !== "success" || busy || error)
      return;
    const timer = setTimeout(() => {
      if (viewRef.current === "notice") void run(button);
    }, 2500);
    return () => clearTimeout(timer);
  }, [view, notice, busy, error]);

  // Poll only while a menu is visible. The grace period allows crossing
  // between the widget and panel, including the gap on Linux.
  useEffect(() => {
    if (view !== "menu" || busy) return;
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let outsideSince: number | undefined;
    let logged = false;
    async function tick() {
      if (!alive || viewRef.current !== "menu" || lock.current) return;
      try {
        const inside = await pointerInMenu();
        if (!alive || viewRef.current !== "menu" || lock.current) return;
        const now = performance.now();
        if (inside) {
          outsideSince = undefined;
        } else {
          outsideSince ??= now;
          if (now - outsideSince >= 250) {
            closeMenu();
            return;
          }
        }
        logged = false;
      } catch (e) {
        outsideSince = undefined;
        if (!logged) console.error("FaultQuill hover:", e);
        logged = true;
      }
      if (alive && viewRef.current === "menu" && !lock.current)
        timer = setTimeout(() => void tick(), 50);
    }
    timer = setTimeout(() => void tick(), 50);
    return () => {
      alive = false;
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [view, busy]);

  // Same serialized close path for Esc, hover and dismiss button.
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
      if (viewRef.current === "menu" || viewRef.current === "notice") {
        event.preventDefault();
        closeMenu();
      } else if (viewRef.current === "write" || viewRef.current === "capture") {
        event.preventDefault();
        cancelForm();
      }
    }
    function blur() {
      if (viewRef.current === "menu" && !lock.current) closeMenu();
    }
    window.addEventListener("keydown", key);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("blur", blur);
    };
  }, [view, ready]);

  function openMenu(focus: boolean) {
    if (
      !ready ||
      lock.current ||
      viewRef.current === "capturing" ||
      viewRef.current === "write" ||
      viewRef.current === "capture" ||
      viewRef.current === "notice"
    )
      return;
    if (viewRef.current === "menu") {
      if (focus) {
        void run(async () => {
          const kind = reportRef.current.active ? "active_menu" : "idle_menu";
          await showPanel(kind, true);
        });
      }
      return;
    }
    void run(async () => {
      setError(null);
      setNotice(null);
      try {
        const kind = reportRef.current.active ? "active_menu" : "idle_menu";
        await present("menu", kind, undefined, focus);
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
        reportRef.current = state;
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
    if (!reportRef.current.active) return;
    void run(async () => {
      clearForm();
      setCurrentView("capturing");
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
      setReport(state);
      reportRef.current = state;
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
      const cleared = { active: false, item_count: 0 };
      setReport(cleared);
      reportRef.current = cleared;
      await showNotice("success", "Relatório salvo: PDF, ODT e ZIP");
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
        const state = await getReportState();
        setReport(state);
        reportRef.current = state;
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
