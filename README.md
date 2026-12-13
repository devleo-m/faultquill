<div align="center">
  <img src="./assets/brand/faultquill-logo.svg" alt="FaultQuill" width="600" />

  <br/>
  <br/>

  **Capture. Annotate. Report.**

  A local-first desktop QA tool for developers who need to turn manual testing sessions into structured, shareable reports — without leaving the desktop.

  <br/>

  ![Status](https://img.shields.io/badge/status-active_development-A78BFA?style=flat-square&labelColor=18171C)
  ![Platform](https://img.shields.io/badge/platform-Linux-F5F3FA?style=flat-square&labelColor=35313F)
  ![Stack](https://img.shields.io/badge/stack-Rust_%2B_Tauri_%2B_React-A78BFA?style=flat-square&labelColor=18171C)
  ![License](https://img.shields.io/badge/license-MIT-A78BFA?style=flat-square&labelColor=18171C)

</div>

---

## What is FaultQuill?

FaultQuill is a desktop application that streamlines manual QA sessions. Instead of juggling screenshot tools, image editors, text files, and file managers, the tester works in one place: capture a region of the screen, annotate it, describe the problem, save the finding, and immediately resume testing.

At the end of a session, FaultQuill generates a Markdown report with relative image links — ready to hand off to a developer, attach to a ticket, or pass to a code review agent.

**Key properties:**

- **Offline and local-first** — no accounts, no cloud, no telemetry. All data lives on the user's filesystem.
- **Privacy by default** — evidence files and metadata are stored with `0600`/`0700` permissions. Only the final annotated screenshot is kept; original captures are discarded.
- **Atomic persistence** — every write uses a stage-then-rename pattern with `fsync` before commit, so a crash at any point leaves data in a known-good state.
- **Single binary** — Tauri produces a self-contained desktop executable with a minimal system footprint.

---

## Tech stack

| Layer | Technology |
|---|---|
| Core logic | **Rust** — file I/O, validation, session lifecycle, persistence |
| Desktop shell | **Tauri 2** — native window, IPC, OS dialog, capabilities model |
| Frontend | **React 19 + TypeScript** — workspace and session UI |
| Bundler | **Vite** |
| Screen capture | **Flameshot** (annotation + region selection on Linux) |
| Persistence | Versioned JSON metadata + PNG evidence on the local filesystem |
| Reporting | Deterministic Markdown generated from canonical session data |
| CI | GitHub Actions — Rust tests, TypeScript tests, type-check, lint, format |

---

## Architecture highlights

### Capability-based IPC security

The frontend never receives filesystem paths or raw data. All commands are declared in a Tauri capability file; any command not listed is rejected at the framework level before it reaches Rust code.

```
Frontend (React) → Tauri IPC → Rust command handlers → filesystem
```

The command surface is intentionally minimal: `get_workspace`, `create_project`, `start_session`, `capture_evidence`, `save_finding`, `update_finding`, `delete_finding`, `finalize_session`, `discard_draft`.

### Atomic write protocol

Every metadata mutation follows the same pattern to guarantee no partial writes survive a crash:

```
1. Write to .tmp-<uuid> with mode 0o600
2. fsync() to flush kernel buffers
3. rename() — this is the atomic commit point
4. fsync() parent directory to flush the directory entry
5. Remove temp file on any failure before the rename
```

Orphaned `.tmp-*`, `.pending-*`, and `.discarded-*` entries from previous crashes are cleaned up automatically on the next startup.

### Session and finding lifecycle

```
Project (UUID, name, output root)
  └── Session (UUID, title, status: active | finalized)
        ├── .draft/          ← in-progress finding (images + optional text)
        ├── findings/
        │     ├── FQ-001/   ← committed finding (finding.json + evidence PNGs)
        │     └── FQ-002/
        └── session.json
```

Sessions are published via staged directory rename (`.pending-<uuid>` → `<session-id>`). Findings are committed the same way (`.draft` → `findings/FQ-NNN`). An OS-level advisory lock ensures a single writer at all times.

### Schema versioning

All persisted files (`session.json`, `finding.json`, `projects.json`) carry a `schema_version` field. A version mismatch blocks operations and returns a clear error — no silent schema migrations, no data resets.

---

## Project structure

```
faultquill/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs          # Tauri command handlers, app setup
│   │   ├── workspace.rs     # Store, project/session logic, registry
│   │   ├── findings.rs      # Finding lifecycle, evidence, capture state
│   │   └── capture.rs       # Flameshot provider, PNG validation
│   ├── capabilities/        # Tauri IPC permission declarations
│   └── permissions/         # Per-command allow/deny rules
├── src/
│   ├── Workspace.tsx        # Main workspace and session UI
│   ├── FindingForm.tsx      # Finding entry and edit form
│   └── native.ts            # Typed IPC bindings
└── docs/
    └── ARCHITECTURE.md
```

---

## Workflow

1. Create a project and choose a local output folder.
2. Start a named QA session.
3. Minimize FaultQuill and use the application under test normally.
4. Click **Capture screenshot** to trigger Flameshot — annotate and accept.
5. Describe the problem, set optional severity and category, save the finding.
6. Repeat across the session; findings accumulate in `findings/FQ-NNN/`.
7. Edit or delete any finding before finalizing.
8. Finalize the session to generate `REPORT.md`.

---

## Persistence and recovery

FaultQuill is designed to never silently lose data:

- A crash during a write leaves a `.tmp-*` orphan that is cleaned on next start — the previous committed state is unaffected.
- A crash during session creation leaves a `.pending-*` orphan — the session never appears in the workspace until fully committed.
- A crash during `delete_finding` leaves a `.deleted-*` orphan — cleaned on next start, never causes data corruption.
- Malformed or schema-mismatched metadata returns an error; nothing is auto-reset.
- Draft evidence and text survive restarts and are recovered automatically on `get_workspace`.

---

## Running locally

**Prerequisites:** [Tauri v2 Linux prerequisites](https://v2.tauri.app/start/prerequisites/), Node 22+, pnpm 10+, Rust 1.100+, Flameshot.

```bash
pnpm install --frozen-lockfile
pnpm tauri dev          # development build with hot reload
pnpm check              # type-check + lint + format
pnpm test               # Vitest frontend tests
cargo test              # Rust integration tests (from src-tauri/)
pnpm tauri build --no-bundle  # release binary (no installer)
```

---

## Test coverage

The test suite covers both the Rust core and the React frontend:

**Rust (27 tests):** session lifecycle and state transitions, restart recovery, single-writer enforcement, symlink rejection, corrupt metadata detection, orphan cleanup, finding atomicity, `update_finding` staged replace, `delete_finding` staged remove, file permission verification, provider cancellation.

**Frontend (20 tests):** workspace mutations, session start/finalize confirmation flow, capture and draft lifecycle, save failure recovery with stale guard, finding edit and delete confirmation flows, IPC command signatures.

---

## Development status

| Task | Status |
|---|---|
| FQ-001 Project foundation | Merged |
| FQ-002 Capture proof of concept | Merged |
| FQ-003 Runnable desktop + CI | Merged |
| FQ-004 Projects, sessions, workspace controls | Merged |
| FQ-005 Capture and finding workflow | Merged |
| FQ-006 Reliable persistence and recovery | **Merged** |
| FQ-007 Markdown reports and session review | Pending |
| FQ-008 Local QA, performance, packaging | Pending |
| FQ-009 Release pipeline and MVP acceptance | Pending |

---

## Contributing

Default integration branch is `development`. Feature branches target `development` via pull request. The `master` branch receives only reviewed, accepted releases. [Conventional Commits](https://www.conventionalcommits.org/) are used throughout. See [ROADMAP.md](ROADMAP.md) for task ordering and [ARCHITECTURE.md](docs/ARCHITECTURE.md) for design constraints.

---

## License

MIT. See [LICENSE](LICENSE).
