import { useState } from "react";
import logo from "../assets/brand/faultquill-logo.svg";
import { getRuntimeInfo, type RuntimeInfo } from "./native";

type Status =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "ready"; info: RuntimeInfo }
  | { kind: "error" };

export default function App() {
  const [status, setStatus] = useState<Status>({ kind: "idle" });

  async function verifyRuntime() {
    setStatus({ kind: "checking" });
    try {
      setStatus({ kind: "ready", info: await getRuntimeInfo() });
    } catch {
      setStatus({ kind: "error" });
    }
  }

  return (
    <main className="shell">
      <header className="brand">
        <img src={logo} alt="FaultQuill" width="248" />
        <span className="stage">Foundation · FQ-003</span>
      </header>
      <section className="panel" aria-labelledby="heading">
        <p className="eyebrow">LOCAL WORKSPACE</p>
        <h1 id="heading">Visual QA starts here.</h1>
        <p className="muted">Capture. Annotate. Report.</p>
        <p>
          FaultQuill runs on your desktop. This foundation verifies the native
          connection before projects, sessions and capture are integrated.
        </p>
        <button
          type="button"
          onClick={() => void verifyRuntime()}
          disabled={status.kind === "checking"}
        >
          {status.kind === "checking" ? "Checking…" : "Verify native runtime"}
        </button>
        <div className="runtime" aria-live="polite" aria-atomic="true">
          {status.kind === "idle" && <p>Native connection not checked yet.</p>}
          {status.kind === "checking" && <p>Checking the Rust backend…</p>}
          {status.kind === "error" && (
            <p role="alert">
              Native connection failed. Launch FaultQuill with the Tauri desktop
              command and try again.
            </p>
          )}
          {status.kind === "ready" && (
            <>
              <p className="success">Native connection verified.</p>
              <dl>
                <div>
                  <dt>Version</dt>
                  <dd>{status.info.version}</dd>
                </div>
                <div>
                  <dt>Platform</dt>
                  <dd>{status.info.platform}</dd>
                </div>
                <div>
                  <dt>Architecture</dt>
                  <dd>{status.info.architecture}</dd>
                </div>
              </dl>
            </>
          )}
        </div>
      </section>
      <footer>Local-first · No accounts · No telemetry</footer>
    </main>
  );
}
