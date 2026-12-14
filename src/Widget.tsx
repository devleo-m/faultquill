import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { BrandMark } from "./Icons";
import { widgetSnapshot, widgetToggle, type WidgetSnapshot } from "./native";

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
        onClick={() => {
          void widgetToggle().catch(console.error);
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
