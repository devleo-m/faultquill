import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  captureEvidence,
  createProject,
  deleteFinding,
  discardDraft,
  finalizeSession,
  getWorkspace,
  minimizeWindow,
  saveFinding,
  startSession,
  updateFinding,
  type CommittedFinding,
  type FindingInput,
  type WorkspaceSnapshot,
} from "./native";
import FindingForm from "./FindingForm";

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
  const [editing, setEditing] = useState<CommittedFinding | null>(null);
  const [deleteConfirm, setDeleteConfirm] = useState<string | null>(null);
  const inFlight = useRef(false);
  const active = data?.sessions.find((s) => s.status === "active");
  const capture = data?.capture;
  const hasDraft = (capture?.draft_count ?? 0) > 0;
  const findingsCount = capture?.findings.length ?? 0;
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

  async function run(action: () => Promise<void>, mutation = false) {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (err) {
      setError(message(err));
      if (mutation) setStale(true);
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  }

  function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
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

  function startEdit(finding: CommittedFinding) {
    setEditing(finding);
    setDeleteConfirm(null);
  }

  function finish() {
    if (!active || !confirm || hasDraft) return;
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
          disabled={busy || loading}
          onClick={() =>
            void run(async () => {
              setData(await getWorkspace());
              setStale(false);
              setConfirm(false);
            })
          }
        >
          Reload workspace
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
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
              <p className="muted">{findingsCount} saved findings</p>
              <button
                type="button"
                disabled={
                  busy ||
                  stale ||
                  confirm ||
                  !capture ||
                  capture.draft_count >= 8
                }
                onClick={() =>
                  void run(async () => {
                    const snapshot = await captureEvidence(active.id);
                    if (snapshot !== null) setData(snapshot);
                  }, true)
                }
              >
                {hasDraft ? "Add screenshot" : "Capture screenshot"}
              </button>
              {hasDraft && capture && (
                <FindingForm
                  key={active.id}
                  initial={capture.draft_input}
                  count={capture.draft_count}
                  disabled={busy || stale || confirm}
                  onSave={(input: FindingInput, resume: boolean) =>
                    void run(async () => {
                      const snapshot = await saveFinding(active.id, input);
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
                    void run(async () => {
                      setData(await discardDraft(active.id));
                    }, true)
                  }
                />
              )}
              {hasDraft && (
                <p className="muted">
                  Save or discard the pending finding before finalizing.
                </p>
              )}
              {!hasDraft && editing && active && (
                <FindingForm
                  key={editing.id}
                  initial={editing.input}
                  count={editing.evidence_count}
                  disabled={busy || stale || confirm}
                  onSave={(input: FindingInput) =>
                    void run(async () => {
                      setData(
                        await updateFinding(active.id, editing.id, input),
                      );
                      setEditing(null);
                    }, true)
                  }
                  onDiscard={() => setEditing(null)}
                  editLabel={`Editing ${editing.id}`}
                />
              )}
              {!hasDraft &&
                !editing &&
                capture &&
                capture.findings.length > 0 && (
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
                              disabled={busy || stale || confirm}
                              onClick={() => startEdit(f)}
                            >
                              Edit
                            </button>
                            {deleteConfirm === f.id ? (
                              <>
                                <span>Delete {f.id}?</span>
                                <button
                                  type="button"
                                  disabled={busy || stale}
                                  onClick={() =>
                                    void run(async () => {
                                      setData(
                                        await deleteFinding(active!.id, f.id),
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
                                disabled={busy || stale || confirm}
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
                  disabled={busy}
                  onClick={() => void run(minimizeWindow)}
                >
                  Minimize to desktop
                </button>
                {!confirm && (
                  <button
                    type="button"
                    className="secondary"
                    disabled={busy || stale || hasDraft}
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
                      disabled={busy || stale}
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
              disabled={busy || stale}
            />
            <p className="muted">
              Choose a local QA output folder, preferably outside your source
              repository.
            </p>
            <button
              type="submit"
              disabled={busy || stale || !projectName.trim()}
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
                disabled={busy || stale || !!active}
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
                disabled={busy || stale || !!active}
              />
              <button
                type="submit"
                disabled={busy || stale || !!active || !title.trim()}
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
