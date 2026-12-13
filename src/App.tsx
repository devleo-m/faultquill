import { useState } from "react";
import Workspace from "./Workspace";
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
        <span className="stage">Workspace · FQ-004</span>
      </header>
      <Workspace />
      <section className="panel" aria-labelledby="heading">
        <p className="eyebrow">LOCAL WORKSPACE</p>
        <h1 id="heading">Native runtime</h1>
        <p className="muted">Capture. Annotate. Report.</p>
        <p>Verify the native connection for the desktop workspace.</p>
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
