import { useEffect, useRef, useState, type PointerEvent } from "react";
import type { CapturePreview, Rect } from "./native";
import { Icon } from "./Icons";

type Point = { x: number; y: number };
type Viewport = { left: number; top: number; width: number; height: number };
const MAX_MARKS = 64;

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

export function clampPoint(point: Point, rect: Rect): Point {
  return {
    x: Math.max(rect.x, Math.min(rect.x + rect.width, point.x)),
    y: Math.max(rect.y, Math.min(rect.y + rect.height, point.y)),
  };
}

type Props = {
  preview: CapturePreview;
  busy: boolean;
  error: string | null;
  onConfirm: (crop: Rect, marks: Rect[]) => void;
  onCancel: () => void;
};

function RedRect({ rect: r }: { rect: Rect }) {
  const t = 3;
  if (r.width <= t * 2 || r.height <= t * 2) {
    return <rect {...r} fill="var(--annotation)" pointerEvents="none" />;
  }
  return (
    <rect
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
}

export default function CaptureEditor({
  preview,
  busy,
  error,
  onConfirm,
  onCancel,
}: Props) {
  const whole = { x: 0, y: 0, width: preview.width, height: preview.height };
  const [marks, setMarks] = useState<Rect[]>([]);
  const [drag, setDrag] = useState<Rect | null>(null);
  const origin = useRef<{ pointerId: number; point: Point } | null>(null);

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
      whole,
    );
  }

  function start(event: PointerEvent<SVGSVGElement>) {
    if (
      busy ||
      event.button !== 0 ||
      origin.current ||
      marks.length >= MAX_MARKS
    )
      return;
    const p = point(event);
    if (!p) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    origin.current = { pointerId: event.pointerId, point: p };
    setDrag(rectBetween(p, p));
  }

  function move(event: PointerEvent<SVGSVGElement>) {
    const first = origin.current;
    if (busy || !first || first.pointerId !== event.pointerId) return;
    const p = point(event);
    if (p) setDrag(rectBetween(first.point, clampPoint(p, whole)));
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
    const rect = rectBetween(first.point, clampPoint(p, whole));
    if (rect.width < 2 || rect.height < 2) return;
    setMarks((previous) =>
      previous.length < MAX_MARKS ? [...previous, rect] : previous,
    );
  }

  function abortDrag(event: PointerEvent<SVGSVGElement>) {
    if (origin.current?.pointerId === event.pointerId) {
      origin.current = null;
      setDrag(null);
    }
  }

  function clearMarks() {
    if (busy || origin.current) return;
    setMarks([]);
    setDrag(null);
  }

  function confirm() {
    if (busy || origin.current) return;
    onConfirm(whole, marks);
  }

  return (
    <section className="capture-editor" aria-label="Editor de captura">
      <svg
        className="capture-surface"
        viewBox={`0 0 ${whole.width} ${whole.height}`}
        preserveAspectRatio="xMidYMid meet"
        onPointerDown={start}
        onPointerMove={move}
        onPointerUp={end}
        onPointerCancel={abortDrag}
        onLostPointerCapture={abortDrag}
        aria-label="Imagem capturada"
      >
        <image
          href={`data:image/png;base64,${preview.image_base64}`}
          x="0"
          y="0"
          width={whole.width}
          height={whole.height}
          pointerEvents="none"
        />
        {marks.map((rect, i) => (
          <RedRect key={i} rect={rect} />
        ))}
        {drag && <RedRect rect={drag} />}
      </svg>
      <div className="capture-toolbar">
        <span>Arraste para marcar em vermelho</span>
        <button
          type="button"
          disabled={busy || !marks.length || !!drag}
          onClick={() => setMarks((previous) => previous.slice(0, -1))}
        >
          <Icon name="undo" /> Desfazer
        </button>
        <button
          type="button"
          disabled={busy || !marks.length || !!drag}
          onClick={clearMarks}
        >
          <Icon name="selection" /> Limpar marcações
        </button>
        <button type="button" disabled={busy} onClick={onCancel}>
          <Icon name="close" /> Cancelar
        </button>
        <button
          type="button"
          className="capture-confirm"
          disabled={busy || !!drag}
          onClick={confirm}
        >
          <Icon name="check" /> Confirmar
        </button>
      </div>
      {error && (
        <p className="error-msg capture-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
