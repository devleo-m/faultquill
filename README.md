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

FQ-007 implements derived Markdown reports with relative image links from canonical JSON and PNG evidence.

**Key properties:**

- **Offline and local-first** — no accounts, no cloud, no telemetry. All data lives on the user's filesystem.
- **Privacy by default** — evidence files and metadata are stored with `0600`/`0700` permissions. Only the final annotated screenshot is kept; original captures are discarded.
- **Atomic persistence** — staged writes and directory synchronization protect canonical data; interrupted operations can still require recovery. Unacknowledged changes are not guaranteed.
- **Desktop executable** — Tauri builds a Linux executable requiring the supported system libraries and Flameshot for capture. Resource usage remains to be measured.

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

The frontend receives display-only output paths and metadata, but cannot submit arbitrary filesystem destinations or access a general filesystem API. All commands are declared in a Tauri capability file; any command not listed is rejected at the framework level before it reaches Rust code.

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

Recognized interrupted artifacts are preserved in private `.recovery` directories on reload, rather than automatically deleted.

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
- A legacy `.deleted-*` artifact is inspected and quarantined on recovery. New explicit deletions move the finding out of the active list into `.recovery` after reserving its ID.
- Malformed or schema-mismatched metadata returns an error; nothing is auto-reset.
- Acknowledged draft text and evidence are recovered on `get_workspace`; an abrupt exit can lose unsaved input during the debounce or an interrupted write.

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

**Rust:** session lifecycle and state transitions, restart recovery, single-writer enforcement, symlink rejection, corrupt metadata detection, orphan cleanup, finding atomicity, `update_finding` staged replace, `delete_finding` staged remove, file permission verification, provider cancellation.

**Frontend:** workspace mutations, session start/finalize confirmation flow, capture and draft lifecycle, save failure recovery with stale guard, finding edit and delete confirmation flows, IPC command signatures.

---

## Development status

| Task | Status |
|---|---|
| FQ-001 Project foundation | Merged |
| FQ-002 Capture proof of concept | Merged |
| FQ-003 Runnable desktop + CI | Merged |
| FQ-004 Projects, sessions, workspace controls | Merged |
| FQ-005 Capture and finding workflow | Merged |
| FQ-006 Reliable persistence and recovery | R2 merged; CI passed; manual acceptance pending |
| FQ-007 Markdown reports and session review | Merged (PR #17); CI passed; manual acceptance pending |
| FQ-008 Local QA, performance, packaging | Merged (PRs #18–21); package CI passed; manual acceptance pending |
| FQ-009 Release pipeline and MVP acceptance | Implementation; acceptance and publication pending |

---

## Contributing

Default integration branch is `development`. Feature branches target `development` via pull request. The `master` branch receives only reviewed, accepted releases. [Conventional Commits](https://www.conventionalcommits.org/) are used throughout. See [ROADMAP.md](ROADMAP.md) for task ordering and [ARCHITECTURE.md](docs/ARCHITECTURE.md) for design constraints.

---

## License

MIT. See [LICENSE](LICENSE).

## FQ-006-R2 — Recovery and editing

Draft input uses a 500 ms debounce, stable draft UUID and atomic metadata. Ordinary close attempts to flush new-finding text; unsaved edits of committed findings must be saved or explicitly cancelled before closing. Capture has a five-minute deadline and explicit cancellation of the launched child. Unknown nonzero exits remain ambiguous and require local verification. Startup/reload validates registered sessions and decoded PNGs. Unavailable or damaged projects are identified; all mutations remain disabled until recovery succeeds. Recognized interrupted artifacts, explicitly deleted findings and discarded drafts are retained privately in .recovery for manual review. This is not secure erasure. The per-session finding-sequence.json high-water mark reserves IDs before publication and deletion. Migration starts from the highest ID still observable in live findings or valid legacy deletion artifacts; IDs permanently erased by an older version cannot be reconstructed. Reports, preview, global shortcut and package validation remain pending. No CI or manual acceptance is claimed for R2 until verified.


## FQ-007 — Reports and review

FQ-007 generates a deterministic `REPORT.md` when a session is created, a finding is committed/edited/deleted, and a session is finalized. Reload regenerates missing or stale reports after successful recovery; report generation never rolls back a committed finding. The Session review & report panel reads active and finalized sessions, exposes report status, offers manual regeneration, opens the session directory with the local desktop file manager, and previews individual images on demand. The initial FQ-007 preview was a maximum 384-pixel-edge thumbnail; FQ-008 increases this to 768 pixels. The original evidence is unchanged. It is generated in memory and not persisted. The report only includes committed findings and relative links. To share a report, copy `REPORT.md` and the `findings/` directory together; do not include `.draft`, `.recovery`, app-data or unpublished artifacts. Inspect evidence for sensitive content before sharing. No cloud, extra dependencies or automatic upload is introduced. FQ-007 PR and development CI passed; local acceptance remains pending. FQ-006-R2 CI passed on PR #15 and development; its real Ubuntu acceptance remains unverified in the repository.

## Ubuntu installation and global capture (FQ-008)

Build locally with `pnpm tauri build --bundles deb`. Inspect the package under `src-tauri/target/release/bundle/deb/` and install the actual `.deb` with apt. The desktop entry/icon are generated by Tauri; Flameshot and xdg-utils are runtime dependencies. Configure a system keyboard shortcut to run `/usr/bin/faultquill --capture` (suggested Ctrl+Alt+Shift+F, or any free combination). Start FaultQuill and an active session first. The shortcut sends a fixed local request to the existing process; it never starts a second GUI. The manual Capture button remains available. No global key logger or network service. Preview up to 768 pixels on demand directly beside the finding form; original PNGs remain unchanged. Install, shortcut behavior on the actual compositor, CPU/RSS and latency measurements must be recorded in [Ubuntu QA](docs/QA-UBUNTU.md) before FQ-008 acceptance. No new dependencies in Rust/npm. No automatic update or publication yet.

## Release and distribution (FQ-009)

The Rust release utility `fq-release` shares the existing QA crate and lockfile. It validates Debian packages, collects a conservative third-party notice inventory, stages release assets and verifies acceptance. The tag-driven GitHub workflow reuses CI and creates only a draft release after recorded approval. See [Release process](docs/RELEASE.md), [Ubuntu QA](docs/QA-UBUNTU.md), [Acceptance record](docs/RELEASE-ACCEPTANCE.md) and [Third-party notices](docs/THIRD-PARTY-NOTICES.md). Version 0.1.0 remains a candidate until all gates pass. Publication is manual.
