import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { BrandMark } from "./Icons";
import { widgetOpen, widgetSnapshot, type WidgetSnapshot } from "./native";

const initial: WidgetSnapshot = {
  revision: -1,
  ready: false,
  active: false,
  item_count: 0,
  busy: true,
  menu_open: false,
};

export default function Widget() {
  const [state, setState] = useState(initial);
  // Prevents hover from reopening while pointer remains over button after a close.
  // Re-armed on pointer leave.
  const hoverFired = useRef(false);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    const accept = (next: WidgetSnapshot) => {
      if (alive)
        setState((old) => (next.revision >= old.revision ? next : old));
    };
    void (async () => {
      try {
        const stop = await listen<WidgetSnapshot>("fq:widget-state", (event) =>
          accept(event.payload),
        );
        if (!alive) {
          stop();
          return;
        }
        unlisten = stop;
        accept(await widgetSnapshot());
      } catch (error) {
        if (alive) console.error("FaultQuill widget:", error);
      }
    })();
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  return (
    <div className="fixed-widget">
      <button
        type="button"
        className={`fab${state.active ? " fab-active" : ""}`}
        aria-label="FaultQuill"
        aria-expanded={state.menu_open}
        disabled={!state.ready || state.busy}
        onPointerEnter={(event) => {
          if (event.pointerType !== "mouse" || !state.ready || state.busy)
            return;
          if (hoverFired.current) return;
          hoverFired.current = true;
          void widgetOpen(false).catch(console.error);
        }}
        onPointerLeave={() => {
          hoverFired.current = false;
        }}
        onClick={() => {
          if (!state.ready || state.busy) return;
          void widgetOpen(true).catch(console.error);
        }}
      >
        <BrandMark />
        {state.active && state.item_count > 0 && (
          <span className="fab-badge" aria-hidden="true">
            {state.item_count > 999 ? "999+" : state.item_count}
          </span>
        )}
      </button>
    </div>
  );
}
