import { useEffect, useId, useRef, useState, type PointerEvent } from "react";
import type { CapturePreview, Rect } from "./native";
import { Icon } from "./Icons";

type Point = { x: number; y: number };
type Viewport = { left: number; top: number; width: number; height: number };

// Match SVG preserveAspectRatio="xMidYMid meet", including letterboxing and HiDPI.
export function imagePoint(
  client: Point,
  viewport: Viewport,
  bounds: Rect,
): Point | null {
  const scale = Math.min(
    viewport.width / bounds.width,
    viewport.height / bounds.height,
  );
  if (!Number.isFinite(scale) || scale <= 0) return null;
  const left = viewport.left + (viewport.width - bounds.width * scale) / 2;
  const top = viewport.top + (viewport.height - bounds.height * scale) / 2;
  return {
    x:
      bounds.x +
      Math.round(
        Math.max(0, Math.min(bounds.width, (client.x - left) / scale)),
      ),
    y:
      bounds.y +
      Math.round(
        Math.max(0, Math.min(bounds.height, (client.y - top) / scale)),
      ),
  };
}

export function rectBetween(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}

type Props = {
  preview: CapturePreview;
  busy: boolean;
  error: string | null;
  onConfirm: (crop: Rect, marks: Rect[]) => void;
  onCancel: () => void;
};

export default function CaptureEditor({
  preview,
  busy,
  error,
  onConfirm,
  onCancel,
}: Props) {
  const whole = { x: 0, y: 0, width: preview.width, height: preview.height };
  const [crop, setCrop] = useState<Rect | null>(null);
  const [marks, setMarks] = useState<Rect[]>([]);
  const [drag, setDrag] = useState<Rect | null>(null);
  const origin = useRef<{ pointerId: number; point: Point } | null>(null);
  const bounds = crop ?? whole;
  const clip = useId().replace(/:/g, "-");

  useEffect(() => {
    function key(event: KeyboardEvent) {
      if (event.key === "Escape" && !busy) {
        event.preventDefault();
        onCancel();
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [busy, onCancel]);

  function point(event: PointerEvent<SVGSVGElement>) {
    return imagePoint(
      { x: event.clientX, y: event.clientY },
      event.currentTarget.getBoundingClientRect(),
      bounds,
    );
  }

  function start(event: PointerEvent<SVGSVGElement>) {
    if (
      busy ||
      event.button !== 0 ||
      origin.current ||
      (crop && marks.length >= 64)
    )
      return;
    const p = point(event);
    if (!p) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    origin.current = { pointerId: event.pointerId, point: p };
    setDrag(rectBetween(p, p));
  }
  function move(event: PointerEvent<SVGSVGElement>) {
    const first = origin.current;
    if (!first || first.pointerId !== event.pointerId) return;
    const p = point(event);
    if (p) setDrag(rectBetween(first.point, p));
  }
  function end(event: PointerEvent<SVGSVGElement>) {
    const first = origin.current;
    if (!first || first.pointerId !== event.pointerId) return;
    const p = point(event);
    origin.current = null;
    setDrag(null);
    if (event.currentTarget.hasPointerCapture(event.pointerId))
      event.currentTarget.releasePointerCapture(event.pointerId);
    if (!p || busy) return;
    const rect = rectBetween(first.point, p);
    if (rect.width < 2 || rect.height < 2) return;
    if (!crop) setCrop(rect);
    else setMarks((previous) => [...previous, rect]);
  }
  function abortDrag(event: PointerEvent<SVGSVGElement>) {
    if (origin.current?.pointerId === event.pointerId) {
      origin.current = null;
      setDrag(null);
    }
  }
  function resetSelection() {
    origin.current = null;
    setDrag(null);
    setCrop(null);
    setMarks([]);
  }
  function confirm() {
    if (!crop || busy || origin.current) return;
    onConfirm(
      crop,
      marks.map((mark) => ({
        ...mark,
        x: mark.x - crop.x,
        y: mark.y - crop.y,
      })),
    );
  }
  const outline = (r: Rect, key: string | number) => {
    // Match the Rust inward-only 3 px border. Narrow marks become solid red.
    if (r.width <= 6 || r.height <= 6)
      return (
        <rect key={key} {...r} fill="var(--annotation)" pointerEvents="none" />
      );
    const t = 3;
    return (
      <rect
        key={key}
        x={r.x + t / 2}
        y={r.y + t / 2}
        width={r.width - t}
        height={r.height - t}
        fill="none"
        stroke="var(--annotation)"
        strokeWidth={t}
        pointerEvents="none"
      />
    );
  };
  return (
    <section className="capture-editor" aria-label="Editor de captura">
      <div className="capture-toolbar">
        <span>
          {crop
            ? "Marque com retângulos vermelhos"
            : "Arraste para selecionar a região"}
        </span>
        {crop && (
          <button
            type="button"
            disabled={busy || !marks.length || !!drag}
            onClick={() => setMarks((previous) => previous.slice(0, -1))}
          >
            <Icon name="undo" /> Desfazer
          </button>
        )}
        {crop && (
          <button
            type="button"
            disabled={busy || !!drag}
            onClick={resetSelection}
          >
            <Icon name="selection" /> Nova seleção
          </button>
        )}
        <button type="button" disabled={busy} onClick={onCancel}>
          <Icon name="close" /> Cancelar
        </button>
        {crop && (
          <button
            type="button"
            className="capture-confirm"
            disabled={busy || !!drag}
            onClick={confirm}
          >
            <Icon name="check" /> Confirmar
          </button>
        )}
      </div>
      {error && (
        <p className="error-msg" role="alert">
          {error}
        </p>
      )}
      <svg
        className="capture-surface"
        viewBox={`${bounds.x} ${bounds.y} ${bounds.width} ${bounds.height}`}
        preserveAspectRatio="xMidYMid meet"
        onPointerDown={start}
        onPointerMove={move}
        onPointerUp={end}
        onPointerCancel={abortDrag}
        onLostPointerCapture={abortDrag}
        aria-label="Imagem capturada"
      >
        <defs>
          <clipPath id={clip}>
            <rect {...bounds} />
          </clipPath>
        </defs>
        <g clipPath={`url(#${clip})`}>
          <image
            href={`data:image/png;base64,${preview.image_base64}`}
            x="0"
            y="0"
            width={preview.width}
            height={preview.height}
            pointerEvents="none"
          />
          {marks.map((mark, i) => outline(mark, i))}
          {drag &&
            (crop ? (
              outline(drag, "drag")
            ) : (
              <rect
                {...drag}
                fill="#a78bfa22"
                stroke="#a78bfa"
                strokeWidth="2"
                vectorEffect="non-scaling-stroke"
                pointerEvents="none"
              />
            ))}
        </g>
      </svg>
    </section>
  );
}
