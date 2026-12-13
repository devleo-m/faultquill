import { useEffect, useRef, useState, type FormEvent } from "react";
import type { FindingInput } from "./native";

const empty: FindingInput = {
  description: "",
  expected: "",
  category: "",
  severity: "",
};
interface Props {
  initial: FindingInput | null;
  count: number;
  disabled: boolean;
  onChange?: (input: FindingInput) => void;
  editLabel?: string;
  cancelDisabled?: boolean;
  onSave: (input: FindingInput, resume: boolean) => void;
  onDiscard: () => void;
}
export default function FindingForm({
  initial,
  count,
  disabled,
  onChange,
  onSave,
  onDiscard,
  editLabel,
  cancelDisabled,
}: Props) {
  const [input, setInput] = useState<FindingInput>(() => initial ?? empty);
  const [confirm, setConfirm] = useState(false);
  const descriptionRef = useRef<HTMLTextAreaElement>(null);
  const focused = useRef(false);
  useEffect(() => {
    if (!disabled && !focused.current) {
      focused.current = true;
      descriptionRef.current?.focus();
    }
  }, [disabled]);
  const set = (field: keyof FindingInput, value: string) => {
    const next = { ...input, [field]: value };
    setInput(next);
    onChange?.(next);
  };
  const valid =
    input.description.trim().length > 0 &&
    new TextEncoder().encode(input.description).length <= 16 * 1024 &&
    new TextEncoder().encode(input.expected).length <= 16 * 1024;
  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!disabled && !confirm && valid) onSave(input, !editLabel);
  }
  return (
    <form
      className="finding-form"
      onSubmit={save}
      aria-labelledby="finding-heading"
    >
      <h2 id="finding-heading">{editLabel ?? "New finding"}</h2>
      <p>
        {count} {count === 1 ? "image" : "images"} attached
      </p>
      {!editLabel && (
        <p className="muted">
          Only the annotated screenshots are retained. Redact sensitive
          information in Flameshot before accepting a capture.
        </p>
      )}
      <label htmlFor="finding-description">Problem description</label>
      <textarea
        id="finding-description"
        ref={descriptionRef}
        rows={4}
        value={input.description}
        onChange={(e) => set("description", e.target.value)}
        disabled={disabled || confirm}
        maxLength={16384}
        required
      />
      <label htmlFor="finding-expected">Expected behavior (optional)</label>
      <textarea
        id="finding-expected"
        rows={2}
        value={input.expected}
        onChange={(e) => set("expected", e.target.value)}
        disabled={disabled || confirm}
        maxLength={16384}
      />
      <div className="classification">
        <label>
          Category (optional)
          <select
            value={input.category}
            onChange={(e) => set("category", e.target.value)}
            disabled={disabled || confirm}
          >
            <option value="">Unspecified</option>
            <option value="visual">Visual</option>
            <option value="functional">Functional</option>
            <option value="usability">Usability</option>
            <option value="other">Other</option>
          </select>
        </label>
        <label>
          Severity (optional)
          <select
            value={input.severity}
            onChange={(e) => set("severity", e.target.value)}
            disabled={disabled || confirm}
          >
            <option value="">Unspecified</option>
            <option value="low">Low</option>
            <option value="medium">Medium</option>
            <option value="high">High</option>
            <option value="critical">Critical</option>
          </select>
        </label>
      </div>
      <div className="workspace-actions">
        {editLabel ? (
          <>
            <button type="submit" disabled={disabled || !valid}>
              Save changes
            </button>
            <button
              type="button"
              className="secondary"
              disabled={cancelDisabled}
              onClick={onDiscard}
            >
              Cancel editing
            </button>
          </>
        ) : (
          <>
            <button type="submit" disabled={disabled || confirm || !valid}>
              Save &amp; continue testing
            </button>
            <button
              type="button"
              className="secondary"
              disabled={disabled || confirm || !valid}
              onClick={() => onSave(input, false)}
            >
              Save &amp; stay
            </button>
            {!confirm && (
              <button
                type="button"
                className="secondary"
                disabled={disabled}
                onClick={() => setConfirm(true)}
              >
                Discard draft
              </button>
            )}
            {confirm && (
              <>
                <span>
                  Discard this draft from the session? A private recovery copy
                  is retained.
                </span>
                <button type="button" disabled={disabled} onClick={onDiscard}>
                  Confirm discard
                </button>
                <button
                  type="button"
                  className="secondary"
                  disabled={disabled}
                  onClick={() => setConfirm(false)}
                >
                  Keep draft
                </button>
              </>
            )}
          </>
        )}
      </div>
    </form>
  );
}
