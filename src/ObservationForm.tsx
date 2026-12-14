import type { FormEvent } from "react";
import { Icon } from "./Icons";

type Props = {
  image: string | null;
  title: string;
  text: string;
  busy: boolean;
  error: string | null;
  onTitle: (value: string) => void;
  onText: (value: string) => void;
  onSave: () => void;
  onCancel: () => void;
};

export default function ObservationForm({
  image,
  title,
  text,
  busy,
  error,
  onTitle,
  onText,
  onSave,
  onCancel,
}: Props) {
  const hasContent = Boolean(title.trim() || text.trim() || image);
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!busy && hasContent) onSave();
  }
  return (
    <div className="form-root">
      <form
        className="form-card"
        aria-labelledby="observation-heading"
        aria-busy={busy}
        onSubmit={submit}
      >
        <header className="form-heading">
          <Icon name={image ? "camera" : "pen"} />
          <h2 id="observation-heading">
            {image ? "Nova captura" : "Nova observação"}
          </h2>
          <button
            type="button"
            className="icon-button"
            aria-label="Fechar formulário"
            disabled={busy}
            onClick={onCancel}
          >
            <Icon name="close" />
          </button>
        </header>
        {image && (
          <img
            className="preview-img"
            src={`data:image/png;base64,${image}`}
            alt="Captura"
          />
        )}
        <label>
          Título
          <input
            autoFocus
            value={title}
            maxLength={200}
            disabled={busy}
            onChange={(event) => onTitle(event.target.value)}
            placeholder="Título da observação"
          />
        </label>
        <label>
          Texto
          <textarea
            value={text}
            maxLength={2000}
            rows={image ? 3 : 5}
            disabled={busy}
            onChange={(event) => onText(event.target.value)}
            placeholder="Descreva o que observou…"
          />
        </label>
        {error && (
          <p className="error-msg" role="alert">
            {error}
          </p>
        )}
        <div className="form-actions">
          <button
            type="button"
            className="btn btn-ghost"
            onClick={onCancel}
            disabled={busy}
          >
            Cancelar
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={busy || !hasContent}
          >
            {busy ? "Salvando…" : "Salvar"}
          </button>
        </div>
      </form>
    </div>
  );
}
