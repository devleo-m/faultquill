import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  cancelCapture,
  watchWindowClose,
  captureEvidence,
  createProject,
  discardDraft,
  finalizeSession,
  getWorkspace,
  minimizeWindow,
  saveFinding,
  startSession,
  updateFinding,
  deleteFinding,
  type CommittedFinding,
  type FindingInput,
  type WorkspaceSnapshot,
} from "./native";
import FindingForm from "./FindingForm";
import SessionReview from "./SessionReview";
import InlineEvidence from "./InlineEvidence";
import { listenCaptureShortcut, shortcutStatus } from "./shortcutNative";
import { useDraftAutosave } from "./useDraftAutosave";

function message(error: unknown): string {
  return typeof error === "string"
    ? error
    : "Workspace operation failed. Reload before retrying.";
}

export default function Workspace() {
  const [data, setData] = useState<WorkspaceSnapshot | null>(null);
  const [projectId, setProjectId] = useState("");
  const [projectName, setProjectName] = useState("");
  const [title, setTitle] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [confirm, setConfirm] = useState(false);
  const [stale, setStale] = useState(false);
  const [loading, setLoading] = useState(true);
  const inFlight = useRef(false);
  const [editing, setEditing] = useState<CommittedFinding | null>(null);
  const [deleteConfirm, setDeleteConfirm] = useState<string | null>(null);
  const editingRef = useRef(false);
  function selectEdit(value: CommittedFinding | null) {
    editingRef.current = value !== null;
    setEditing(value);
    setDeleteConfirm(null);
  }
  const [capturing, setCapturing] = useState(false);
  const [cancelRequested, setCancelRequested] = useState(false);
  const [closeWarning, setCloseWarning] = useState("");
  const [shortcutMessage, setShortcutMessage] = useState(
    "Checking desktop shortcut…",
  );
  const shortcutHandler = useRef<() => void>(() => undefined);
  const {
    schedule,
    flush,
    pause,
    reset,
    reconcile,
    pendingInput,
    status: autosave,
  } = useDraftAutosave();
  const active = data?.sessions.find((s) => s.status === "active");
  const capture = data?.capture;
  const readOnly = (data?.project_issues.length ?? 0) > 0;
  const hasDraft = (capture?.draft_count ?? 0) > 0;
  const selected =
    data?.projects.find((p) => p.id === projectId) ?? data?.projects[0];

  useEffect(() => {
    let live = true;
    getWorkspace()
      .then((snapshot) => {
        if (live) setData(snapshot);
      })
      .catch((err: unknown) => {
        if (live) setError(message(err));
      })
      .finally(() => {
        if (live) setLoading(false);
      });
    return () => {
      live = false;
    };
  }, []);

  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | undefined;
    watchWindowClose(async (event) => {
      if (inFlight.current || editingRef.current) {
        event.preventDefault();
        setError(
          "Finish or cancel the current operation or edit before closing.",
        );
        return;
      }
      inFlight.current = true;
      setBusy(true);
      try {
        await flush();
      } catch {
        event.preventDefault();
        setError(
          "Cannot close safely: draft text is not saved. Retry or explicitly discard the draft.",
        );
      } finally {
        inFlight.current = false;
        setBusy(false);
      }
    })
      .then((stop) => {
        if (live) unlisten = stop;
        else stop();
      })
      .catch(() => {
        if (live)
          setCloseWarning(
            "Close protection unavailable. Ensure the draft says Saved before closing.",
          );
      });
    return () => {
      live = false;
      unlisten?.();
    };
  }, [flush]);

  async function run(
    action: () => Promise<void>,
    mutation = false,
    mode: "flush" | "pause" = "flush",
  ) {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    setError("");
    try {
      if (mode === "flush") await flush();
      else await pause();
      await action();
    } catch (err) {
      setError(message(err));
      if (mutation) setStale(true);
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  }

  function requestCapture(fromShortcut = false) {
    // Both entry points use the same serialized mutation and autosave flush.
    if (inFlight.current || busy) return;
    if (
      !active ||
      !capture ||
      stale ||
      readOnly ||
      confirm ||
      editingRef.current ||
      deleteConfirm ||
      capture.draft_count >= 8
    ) {
      if (fromShortcut)
        setError(
          "Shortcut ignored: start an active session and finish any pending operation or recovery first (maximum eight images per draft).",
        );
      return;
    }
    void run(async () => {
      setCapturing(true);
      setCancelRequested(false);
      try {
        const snapshot = await captureEvidence(active.id);
        if (snapshot !== null) setData(snapshot);
      } finally {
        setCapturing(false);
        setCancelRequested(false);
      }
    }, true);
  }

  // One stable subscription; refresh its callback with committed React state.
  useEffect(() => {
    shortcutHandler.current = () => requestCapture(true);
  });
  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | undefined;
    listenCaptureShortcut(() => {
      if (live) shortcutHandler.current();
    })
      .then(async (stop) => {
        if (!live) {
          stop();
          return;
        }
        unlisten = stop;
        await shortcutStatus();
        if (live)
          setShortcutMessage(
            "Desktop shortcut listener ready. Configure your Ubuntu shortcut to run faultquill --capture.",
          );
      })
      .catch(() => {
        if (live)
          setShortcutMessage(
            "Desktop shortcut unavailable. Use the Capture screenshot button or restart after checking your Ubuntu runtime.",
          );
      });
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (editingRef.current || deleteConfirm) return;
    void run(async () => {
      const snapshot = await createProject(projectName.trim());
      if (snapshot === null) return;
      setData(snapshot);
      setProjectId(snapshot.projects.at(-1)?.id ?? "");
      setProjectName("");
    }, true);
  }

  function start(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selected || active) return;
    void run(async () => {
      setData(await startSession(selected.id, title.trim()));
      setTitle("");
    }, true);
  }

  function finish() {
    if (!active || !confirm || hasDraft || editingRef.current || deleteConfirm)
      return;
    void run(async () => {
      setData(await finalizeSession(active.id));
      setConfirm(false);
    }, true);
  }

  return (
    <section className="panel workspace" aria-labelledby="workspace-heading">
      <div className="workspace-header">
        <div>
          <p className="eyebrow">LOCAL WORKSPACE</p>
          <h1 id="workspace-heading">Projects &amp; sessions</h1>
        </div>
        <button
          type="button"
          className="secondary"
          disabled={busy || loading || (!!editing && !stale)}
          onClick={() =>
            void run(
              async () => {
                const snapshot = await getWorkspace();
                const current = snapshot.sessions.find(
                  (item) => item.status === "active",
                );
                if (snapshot.project_issues.length === 0) {
                  reconcile(current?.id, snapshot.capture?.draft_id);
                  const pending = pendingInput(
                    current?.id,
                    snapshot.capture?.draft_id,
                  );
                  if (pending && snapshot.capture) {
                    snapshot.capture = {
                      ...snapshot.capture,
                      draft_input: pending,
                    };
                    await flush().catch(() => undefined);
                  }
                }
                if (
                  editing &&
                  (!snapshot.capture?.findings.some(
                    (f) => f.id === editing.id,
                  ) ||
                    current?.id !== active?.id)
                ) {
                  setError(
                    "Edited finding is no longer available. Cancel editing before continuing.",
                  );
                  setStale(true);
                  return;
                }
                setData(snapshot);
                setStale(false);
                setConfirm(false);
                setDeleteConfirm(null);
              },
              false,
              "pause",
            )
          }
        >
          Reload workspace
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
      {closeWarning && <p role="status">{closeWarning}</p>}
      <p className="muted">{shortcutMessage}</p>
      {readOnly && (
        <div role="alert">
          <strong>
            Workspace is read-only until recovery issues are resolved.
          </strong>
          <ul>
            {data?.project_issues.map((issue) => (
              <li key={issue.project_id}>
                {data?.projects.find((p) => p.id === issue.project_id)?.name}:{" "}
                {issue.message}
              </li>
            ))}
          </ul>
          <p>
            Restore the affected folders or inspect the damaged metadata; then
            reload. No data was reset.
          </p>
        </div>
      )}
      {!!data?.recovery_notes.length && (
        <div role="status">
          <strong>Workspace recovery and report notices</strong>
          <ul>
            {data.recovery_notes.map((note, i) => (
              <li key={i}>{note}</li>
            ))}
          </ul>
        </div>
      )}
      {stale && (
        <p role="status">Reload the workspace before making another change.</p>
      )}
      {(loading || (!data && busy)) && <p role="status">Loading workspace…</p>}
      {data && (
        <>
          {active && (
            <div className="active-session">
              <p className="eyebrow">ACTIVE SESSION</p>
              <h2>{active.title}</h2>
              <p>
                {data.projects.find((p) => p.id === active.project_id)?.name}
              </p>
              <p className="muted">
                {capture?.findings_count ?? 0} saved findings
              </p>
              <button
                type="button"
                disabled={
                  busy ||
                  stale ||
                  readOnly ||
                  confirm ||
                  !!editing ||
                  !!deleteConfirm ||
                  !capture ||
                  capture.draft_count >= 8
                }
                onClick={() => requestCapture()}
              >
                {hasDraft ? "Add screenshot" : "Capture screenshot"}
              </button>
              {capturing && (
                <button
                  type="button"
                  className="secondary"
                  disabled={cancelRequested}
                  onClick={() => {
                    setCancelRequested(true);
                    void cancelCapture()
                      .then((accepted) => {
                        if (!accepted) {
                          setCancelRequested(false);
                          setError(
                            "Capture is not cancellable at this instant; retry if it is still running.",
                          );
                        }
                      })
                      .catch((err: unknown) => {
                        setError(message(err));
                        setCancelRequested(false);
                      });
                  }}
                >
                  {cancelRequested ? "Cancelling…" : "Cancel capture"}
                </button>
              )}
              {hasDraft && capture?.draft_id && (
                <InlineEvidence
                  key={`draft:${active.id}:${capture.draft_id}:${capture.draft_count}`}
                  projectId={active.project_id}
                  sessionId={active.id}
                  draftId={capture.draft_id}
                  findingId={null}
                  count={capture.draft_count}
                  disabled={busy || stale || readOnly || confirm}
                  run={run}
                />
              )}
              {hasDraft && capture && (
                <FindingForm
                  key={`${active.id}:${capture.draft_id}`}
                  initial={capture.draft_input}
                  count={capture.draft_count}
                  disabled={busy || stale || readOnly || confirm}
                  onChange={(input) => {
                    if (capture.draft_id)
                      schedule(active.id, capture.draft_id, input);
                  }}
                  onSave={(input: FindingInput, resume: boolean) =>
                    void run(async () => {
                      const snapshot = await saveFinding(active.id, input);
                      reset();
                      setData(snapshot);
                      if (resume) {
                        try {
                          await minimizeWindow();
                        } catch {
                          setError(
                            "Finding saved. Restore or minimize the window using the desktop controls.",
                          );
                        }
                      }
                    }, true)
                  }
                  onDiscard={() =>
                    void run(
                      async () => {
                        const snapshot = await discardDraft(active.id);
                        reset();
                        setData(snapshot);
                      },
                      true,
                      "pause",
                    )
                  }
                />
              )}
              {hasDraft && (
                <p role="status">
                  {autosave === "error"
                    ? "Draft autosave failed — text remains in memory. Retry before closing."
                    : autosave === "pending" || autosave === "saving"
                      ? "Saving draft…"
                      : "Draft saved locally."}
                </p>
              )}
              {hasDraft && autosave === "error" && (
                <button
                  type="button"
                  disabled={busy || readOnly || stale}
                  onClick={() =>
                    void run(async () => {
                      await flush();
                    })
                  }
                >
                  Retry autosave
                </button>
              )}
              {hasDraft && (
                <p className="muted">
                  Save or discard the pending finding before finalizing.
                </p>
              )}
              {!hasDraft && editing && (
                <InlineEvidence
                  key={`preview:${active.id}:${editing.id}`}
                  projectId={active.project_id}
                  sessionId={active.id}
                  draftId={null}
                  findingId={editing.id}
                  count={editing.evidence_count}
                  disabled={busy || stale || readOnly || confirm}
                  run={run}
                />
              )}
              {!hasDraft && editing && (
                <FindingForm
                  key={`edit:${active.id}:${editing.id}`}
                  initial={editing.input}
                  count={editing.evidence_count}
                  disabled={busy || stale || readOnly || confirm}
                  cancelDisabled={busy}
                  editLabel={`Editing ${editing.id}`}
                  onSave={(input) =>
                    void run(async () => {
                      setData(
                        await updateFinding(active.id, editing.id, input),
                      );
                      selectEdit(null);
                    }, true)
                  }
                  onDiscard={() => selectEdit(null)}
                />
              )}
              {!hasDraft && !editing && !!capture?.findings.length && (
                <div className="findings-list">
                  <h3>Saved findings</h3>
                  <ul>
                    {capture.findings.map((f) => (
                      <li key={f.id}>
                        <strong>{f.id}</strong>
                        <span>{f.input.description}</span>
                        <span className="muted">
                          {f.evidence_count}{" "}
                          {f.evidence_count === 1 ? "image" : "images"}
                          {f.input.severity ? ` · ${f.input.severity}` : ""}
                        </span>
                        <div className="finding-actions">
                          <button
                            type="button"
                            className="secondary"
                            disabled={
                              busy ||
                              stale ||
                              readOnly ||
                              confirm ||
                              !!deleteConfirm
                            }
                            onClick={() => selectEdit(f)}
                          >
                            Edit
                          </button>
                          {deleteConfirm === f.id ? (
                            <>
                              <span>Move {f.id} to local recovery?</span>
                              <button
                                type="button"
                                disabled={busy || stale || readOnly || confirm}
                                onClick={() =>
                                  void run(async () => {
                                    setData(
                                      await deleteFinding(active.id, f.id),
                                    );
                                    setDeleteConfirm(null);
                                  }, true)
                                }
                              >
                                Confirm delete
                              </button>
                              <button
                                type="button"
                                className="secondary"
                                disabled={busy}
                                onClick={() => setDeleteConfirm(null)}
                              >
                                Cancel
                              </button>
                            </>
                          ) : (
                            <button
                              type="button"
                              className="secondary"
                              disabled={
                                busy ||
                                stale ||
                                readOnly ||
                                confirm ||
                                !!deleteConfirm
                              }
                              onClick={() => setDeleteConfirm(f.id)}
                            >
                              Delete
                            </button>
                          )}
                        </div>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              <div className="workspace-actions">
                <button
                  type="button"
                  disabled={busy || !!editing || !!deleteConfirm}
                  onClick={() => void run(minimizeWindow)}
                >
                  Minimize to desktop
                </button>
                {!confirm && (
                  <button
                    type="button"
                    className="secondary"
                    disabled={
                      busy ||
                      stale ||
                      readOnly ||
                      hasDraft ||
                      !!editing ||
                      !!deleteConfirm
                    }
                    onClick={() => setConfirm(true)}
                  >
                    Finalize session
                  </button>
                )}
                {confirm && (
                  <>
                    <span>Finalize this session permanently?</span>
                    <button
                      type="button"
                      disabled={
                        busy ||
                        stale ||
                        readOnly ||
                        !!editing ||
                        !!deleteConfirm
                      }
                      onClick={finish}
                    >
                      Confirm finalization
                    </button>
                    <button
                      type="button"
                      className="secondary"
                      disabled={busy}
                      onClick={() => setConfirm(false)}
                    >
                      Cancel
                    </button>
                  </>
                )}
              </div>
            </div>
          )}
          <form onSubmit={add} className="workspace-form">
            <h2>New project</h2>
            <label htmlFor="project-name">Project name</label>
            <input
              id="project-name"
              maxLength={120}
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              required
              disabled={
                busy || stale || readOnly || !!editing || !!deleteConfirm
              }
            />
            <p className="muted">
              Choose a local QA output folder, preferably outside your source
              repository.
            </p>
            <button
              type="submit"
              disabled={
                busy ||
                stale ||
                readOnly ||
                !!editing ||
                !!deleteConfirm ||
                !projectName.trim()
              }
            >
              Choose folder &amp; create project
            </button>
          </form>
          {selected && (
            <form onSubmit={start} className="workspace-form">
              <h2>Start a session</h2>
              <label htmlFor="project-select">Project</label>
              <select
                id="project-select"
                value={selected.id}
                onChange={(e) => setProjectId(e.target.value)}
                disabled={busy || stale || readOnly || !!active}
              >
                {data.projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
              <p className="muted path">
                Output: {selected.output_root}/{selected.id}
              </p>
              <label htmlFor="session-title">Session title</label>
              <input
                id="session-title"
                maxLength={120}
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                required
                disabled={busy || stale || readOnly || !!active}
              />
              <button
                type="submit"
                disabled={
                  busy || stale || readOnly || !!active || !title.trim()
                }
              >
                Start session
              </button>
              {active && (
                <p className="muted">
                  Finalize the active session before starting another.
                </p>
              )}
            </form>
          )}
          {!hasDraft && !editing && (
            <SessionReview
              data={data}
              disabled={busy || stale || confirm || !!deleteConfirm}
              run={run}
            />
          )}
          <div className="workspace-history">
            <h2>Session history</h2>
            {data.sessions.length === 0 ? (
              <p className="muted">No sessions yet.</p>
            ) : (
              <ul>
                {data.sessions.map((session) => (
                  <li key={session.id}>
                    <strong>{session.title}</strong>
                    <span>
                      {
                        data.projects.find((p) => p.id === session.project_id)
                          ?.name
                      }{" "}
                      · {session.status}
                    </span>
                    <time
                      dateTime={new Date(
                        session.created_at_unix * 1000,
                      ).toISOString()}
                    >
                      {new Date(
                        session.created_at_unix * 1000,
                      ).toLocaleString()}
                    </time>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </>
      )}
    </section>
  );
}
