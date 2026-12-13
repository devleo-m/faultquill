# FaultQuill — Architecture

Status: proposed foundation, pending local proof of concept.  
Target: maintainer's Ubuntu workstation.  
Last updated: 2026-12-13.

## 1. Goals and constraints

FaultQuill captures visual evidence from an operating-system desktop, associates it with human-written findings, and produces a portable QA report. It must shorten manual QA for Raycode and CopperLid. It must not require a browser extension, inject code into the application under test, depend on a backend service, or introduce external service charges.

Optimize for a short implementation, low idle resource usage, reliable local writes, and a fast human workflow. Do not build abstractions for unapproved platforms or formats. Ubuntu version, architecture, desktop environment, display server, monitor arrangement and installed tools are unknown until FQ-002.

## 2. Architecture overview

```mermaid
flowchart TD
    U[User / desktop shortcut] --> A[Desktop shell / Tauri]
    A --> C[Capture adapter]
    C --> P[Validated capture and annotation provider]
    P --> C
    C --> D[Finding draft / UI]
    D --> S[Rust session and finding services]
    S --> L[Local filesystem]
    S --> R[Markdown renderer]
    R --> L
    L --> O[REPORT.md + PNG evidence]
```

The intended shell is Tauri 2 with React/TypeScript. A WebView renders FaultQuill's own UI; this does not restrict capture to web applications. Rust owns domain rules, file operations, capture process management, validation and report rendering. The UI owns presentation and user interactions only. Do not create a local HTTP server, microservices, a message broker, or a database.

### Capture decision (blocking FQ-003)

| Candidate | Strategy | Acceptance |
| --- | --- | --- |
| Snipflag | Evaluate the existing application and source at a recorded revision. Reuse a small, maintainable subset or adapt the existing shell only if it saves work. | Ubuntu capture, editing, cancellation, shortcut and offline operation; license provenance; manageable removal of Linear/external integrations. |
| Flameshot | Keep an independent executable; Rust starts a fixed command and receives PNG output. No copy of its source is required. | Annotated PNG, clean cancellation, local shortcut, acceptable Wayland/X11 behavior. |

FQ-003 scope decision: prefer the existing Flameshot CLI proof of concept if it passes the maintainer's Ubuntu validation; defer evaluation and reuse of Snipflag unless Flameshot fails or no longer meets the MVP needs. No Snipflag source or license has been incorporated. Do not bring both providers into the MVP. If local capture fails, stop and document the blocker before selecting a different provider. Record the chosen provider, installed version, installation method, license and actual acceptance evidence here before accepting the foundation.

Flameshot documents `flameshot gui --raw` for raw PNG output. Test the installed version, including accepted and cancelled captures; do not infer success from command availability. A session-level desktop shortcut configured by Ubuntu may be preferable to an in-app global shortcut on Wayland. No root privileges, permission bypasses, constant screen recording, or compositor-specific hacks without approval.

References: [Snipflag source and license](https://github.com/Razee4315/snipflag), [Flameshot CLI](https://flameshot.org/docs/advanced/commandline-options/), [Wayland guidance](https://flameshot.org/docs/guide/wayland-help/), [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

## 3. Proposed repository structure

```text
faultquill/
  README.md
  ROADMAP.md
  docs/ARCHITECTURE.md
  LICENSE                        # after license confirmation
  .gitignore
  .github/workflows/ci.yml
  .github/workflows/release.yml  # only after local release is validated
  package.json
  pnpm-lock.yaml
  src/
    app/
    features/{projects,sessions,findings,capture}/
    components/
    styles/
    assets/brand/
  src-tauri/
    Cargo.toml
    Cargo.lock
    tauri.conf.json
    capabilities/
    src/
      main.rs
      lib.rs
      domain/
      capture/
      storage/
      reports/
      commands/
    tests/
```

This is a target layout, not a claim that files exist. Keep the Rust domain and reporting testable without a GUI; create a separate core crate only if a headless build or test isolation demonstrably requires it. Reused code may alter this layout after the proof of concept. Use explicit modules, not speculative plugin frameworks.

## 4. Domain and session model

- **Project:** stable generated ID, display name, optional project directory reference. Display names are not trusted filesystem paths.
- **Session:** schema version, stable ID, project ID, title/task reference, creation/update timestamps in UTC, state (`active`, `finalized`), and optional manually supplied build/environment notes.
- **Finding:** stable ID, session-local human identifier such as `FQ-001` (never reused within the session), description, optional title, expected behavior, category and severity, timestamps, ordered evidence references. The description is required; other fields must not interrupt fast reporting.
- **Evidence:** generated relative filename, media type, dimensions and capture timestamp. The saved final annotated PNG is the evidence; do not persist an unredacted original by default.
- **Draft:** pending description and captured images; recoverable but excluded from the final report until explicitly saved.

Keep a single active session and a single capture in progress. Do not allocate another capture until the current one is accepted or cancelled. Support a finding without another screenshot only when editing an existing finding; the MVP creation flow requires at least one evidence image. Users can add further evidence before saving or when editing.

Suggested flow: `idle → active → capturing → drafting → saving → active → finalized`. Cancel returns to `active`; a failed save preserves the draft and explains the error. A finalized session is read-only in the MVP; start another session for follow-up testing. Application restart restores active sessions and offers recovery of drafts.

## 5. Local persistence and consistency

Use the OS app-data directory for project registry/preferences and a user-selected output root for sessions. Use generated directory IDs and relative evidence paths. Reports and captures must never be committed automatically or written into a repository without explicit selection.

```text
<output-root>/<project-id>/<session-id>/
  session.json
  REPORT.md
  findings/
    FQ-001/
      finding.json
      evidence-01.png
  .drafts/
  .staging/
```

Canonical data: session metadata and committed finding directories. `REPORT.md` is a projection, not the source of truth. Never parse it back as state.

Create each finding in a staging directory on the same filesystem. Validate images and metadata, flush required data, then rename into its committed location. Use atomic temporary-file replacement for individual metadata and report writes. Serialize mutations through one Rust owner; prevent concurrent application instances from writing the same session (single instance or explicit lock). For edits and deletion, use a staged replacement or tombstone/recovery protocol; never overwrite a committed finding in place without a recoverable transaction. Document the exact protocol and failure behavior before implementing FQ-006. Do not promise a single atomic transaction across unrelated files.

After every committed change, regenerate the report via temporary-file replacement. If report generation fails after the finding has committed, mark the report stale, retain the evidence and retry on startup or explicit regeneration. On restart validate canonical data, recover drafts, reconcile unfinished staging operations, regenerate a missing/stale report and restore the active session. Do not silently discard or repair corrupted evidence. Detect unsupported schema versions and report them clearly. Never reset user data automatically.

Use generated filenames and validate path containment, including symlink boundaries. Do not accept arbitrary paths from the WebView. Create private storage with restrictive permissions where appropriate; warn when a chosen shared directory weakens privacy. Handle missing directories, permissions, disk-full conditions, interrupted writes and malformed JSON. Tests use temporary directories and synthetic images.

## 6. Capture and UI boundary

Use a narrow command interface such as `start_session`, `capture_evidence`, `save_finding`, `update_finding`, `delete_finding`, `finalize_session`, `regenerate_report`, `open_session_folder`. These are proposed contracts, not implemented APIs.

Hide FaultQuill's own capture-triggering window before starting a provider, wait for the appropriate platform transition, and restore only the necessary dialog when a capture completes. Preserve cancellation, do not save an empty file, and do not steal focus unnecessarily. Launch subprocesses without a shell, using fixed arguments and validated executable configuration. Keep UI responsive while waiting; bound PNG bytes and decoded dimensions (limits to be set after local measurements), handle stderr and exit status, and validate the PNG before storage. Avoid re-encoding annotated PNGs unless necessary. Return structured errors; do not log image bytes, descriptions, secrets or unnecessary path details.

The UI needs only a project/session screen, a compact finding dialog, and a review/finalization view. Tray support is desirable on the target environment; a launcher or configured OS shortcut is an acceptable fallback. Reuse the selected tool's annotation UI. Do not build a second editor. Theme tokens derive from Obsidian; accessible foregrounds and focus indicators are required.

## 7. Report format

Markdown is generated deterministically using stable finding order. Preserve user-authored descriptions as text, escape Markdown-sensitive metadata as needed, use relative forward-slash image links and never generate executable HTML from untrusted text. Do not invent steps to reproduce, severity or expected behavior. Fields not supplied are omitted or marked as unspecified. Do not collect application titles, URLs, console logs or system information automatically beyond the explicitly documented capture metadata.

```markdown
# QA Report — Raycode

- Session: Dashboard review
- Status: Active
- Findings: 1

## FQ-001 — Misaligned button

### Observed behavior
The button does not align with the surrounding controls.

### Expected behavior
Use the spacing defined by the design system.

### Evidence
![FQ-001 evidence 1](./findings/FQ-001/evidence-01.png)
```

A recipient needs the report and referenced PNG files. Opening the folder is sufficient for the MVP; ZIP export is optional only if needed after the first real session. Future PDF/ODT renderers must consume the same canonical model, not a separately maintained copy of the data.

## 8. Privacy, security and dependency policy

- Offline runtime, no account, telemetry, HTTP listener, remote resources or AI calls.
- Screenshots only after a user action; no continuous capture or background monitoring.
- Review/redact sensitive pixels before saving; redaction must be baked into the final image, not removable overlay metadata. Do not retain an unredacted original or upload evidence. Use only synthetic data in tests and public issue reports.
- Restrict Tauri capabilities and CSP to the minimum required; no generic shell or arbitrary filesystem access from frontend. Do not grant broad plugin permissions for convenience.
- Validate inputs and paths; no execution of user-written report text. Treat report content as untrusted data when providing it to coding agents.
- Pin dependency versions through lockfiles; audit required third-party licenses, notices and vulnerabilities. Preserve MIT notices when reusing MIT code; review GPL obligations if distributing or modifying GPL components. Do not claim a license decision before confirmation.
- CI must not receive real evidence, credentials or private user configuration. No pull-request secrets, deployment tokens or write permissions unless necessary for an approved release job.

## 9. Performance strategy

No polling loop for capture or unnecessary background work. Lazy-load evidence thumbnails; avoid passing large PNG data repeatedly through UI IPC; use bounded background work for image validation and I/O. Keep UI responsive during capture and persistence. Use release builds for performance measurements. Record Ubuntu version, display server, monitor setup, image size and process tree including WebView/provider children.

Initial goals, not measured guarantees: negligible idle CPU, no continuous capture, finding dialog shown promptly after capture (target p95 under 500 ms excluding provider interaction), local finding save/report update p95 under 500 ms for a representative session of up to 50 findings with typical 1080p evidence. Record RAM for the full process tree before setting a hard budget. Measure at least 20 repetitions, document actual sizes and failures; do not sacrifice correctness to meet a target. No benchmark claims until FQ-008.

## 10. Testing and quality gates

| Layer | Required coverage |
| --- | --- |
| Rust unit | State transitions, ID allocation, input validation, Markdown escaping, stable ordering and relative paths |
| Rust integration | Persistence/reopen, multiple findings, edits/deletes, draft recovery, cancellation/error from fake provider, report regeneration, path escape and malformed metadata |
| Frontend unit | Required description, optional fields, capture state, errors, save/cancel, session review |
| Frontend integration | User flow with mocked native commands, pending/failed save, duplicate capture prevention |
| Manual Ubuntu | Real global shortcut or OS fallback, capture desktop app and browser, annotate/redact, cancel, repeated capture, reopen after termination, report image links and installation |

Inject a fake provider at the capture boundary so CI does not require interactive desktop permissions. Use test fixtures and temp directories. Automated tests are not proof that the real compositor, tray or shortcut works. Record manual acceptance separately. Do not mark a task complete when required validation fails.

## 11. Git, CI and release pipeline

- `main`: stable release branch (respect an existing default branch rather than silently renaming it).
- `development`: integration branch. Task branches: `docs/fq-001-project-foundation`, `chore/fq-002-capture-poc`, `feat/fq-003-app-foundation`, `fix/fq-NNN-short-description`.
- Pull requests from task branches target `development`. Stable promotion is a separate approved PR. Conventional Commits. The maintainer creates branches, applies code, runs tests, commits, pushes and approves/merges.
- Add GitHub Actions CI with the first runnable foundation (FQ-003). Trigger on PRs to `development` and `main`, and pushes to those branches. Use one Ubuntu runner matching the validated target as closely as GitHub supports, minimal `contents: read`, cancellation of superseded runs, bounded job time, locked Rust and pnpm dependencies, and reviewed action revisions. Pin exact toolchain versions and commit lockfiles when creating the runnable scaffold. No matrix for other OSes.
- Mandatory Rust gates: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo build --workspace --release --locked` (run in `src-tauri` or actual workspace root). Frontend gates: `pnpm install --frozen-lockfile`, `pnpm format:check`, `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm build` (scripts must exist and be non-interactive). Install only the validated Tauri Linux prerequisites. Require `git diff --check` locally. A failed gate blocks acceptance.
- Branch protection/rulesets: require passing CI and PRs for integration and stable branches where repository settings/plan permit. Maintainer configures this manually; no fabricated independent approval if working solo.
- CD is local distribution, not server deployment. After manual Ubuntu validation, add a release workflow that builds the tested Linux package (initially `.deb` if compatible), checks versions and SHA-256, uploads build artifacts, and creates a draft GitHub release only from an authorized version tag pointing to stable history. Publishing is manual. Do not release on every commit. Do not enable auto-updates or signing infrastructure before approval. Record unsigned package status and installation instructions.

Reference: [Tauri GitHub pipeline](https://v2.tauri.app/distribute/pipelines/github/).

## 12. Definition of done

A task has a defined scope, complete file changes, appropriate tests, local quality-gate evidence, updated documentation where behavior changes, and a reviewable PR to the intended branch. It is not considered merged until the maintainer confirms the actual PR merge. The MVP is accepted only after a real Raycode or CopperLid session is captured, annotated, saved, reopened and delivered with working image links on the maintainer's Ubuntu workstation. Stop feature expansion after that milestone.


## FQ-004 implementation boundary

The desktop foundation was merged in PR #7; its PR CI passed. The workspace implements schema-v1 project registry and session metadata using `serde_json`, UUIDs and the native Tauri dialog plugin. The Rust core holds an advisory process lock in the application data directory and serializes commands with a mutex. Output roots are selected by the user via native dialog, canonicalized and stored per project. Display names never form paths. Each project contains generated session IDs; the single active session is derived from canonical session files, not duplicated in a separate index. Timestamps are UTC Unix seconds. Metadata reads are bounded to 1 MiB per file.

New session metadata is staged in a private `.pending-<uuid>` directory; rename publishes the session. Individual metadata updates use unique temporary files, file sync, atomic rename, and directory sync. A failed sync after publication requires reloading the workspace; unpublished directories or unreferenced empty project folders may remain and are not automatically removed. FQ-006 will extend recovery for findings and staging. Missing or corrupted metadata blocks writes rather than resetting state. The supported storage environment is a trusted local Linux filesystem; hostile same-user concurrent manipulation and alternate app-data roots are outside the lock guarantee. The native window can be minimized and restored using the Ubuntu dock/taskbar; no tray or capture shortcut is claimed here.

FQ-004 does not integrate capture, findings, reports or release packaging. FQ-002 real capture and cancellation on the target Ubuntu must still be recorded before FQ-005. No new provider is introduced.

## FQ-005 implementation boundary

The capture adapter invokes the independent Flameshot CLI with fixed arguments and bounded stdout. A capture gate serializes capture, save, discard and finalization. The window minimizes before capture and is restored afterward, subject to compositor behavior. The application stores validated annotated PNGs in a single private .draft directory per active session; an explicit save writes versioned finding metadata and publishes the directory into findings/FQ-NNN. The existing session schema is unchanged. Capture and writes run outside the UI thread. A draft blocks finalization. The snapshot exposes counts, not image bytes. Text not yet submitted is held in memory; full draft and staging recovery is FQ-006. Report rendering is FQ-007. The Ubuntu dock is the initial capture/restore entry point; global shortcut and full native desktop acceptance remain pending.

## FQ-006 implementation boundary

A single draft contains draft.json (schema version, UUID draft identity, session ID and exact editable text). The frontend serializes writes and debounces them by 500 ms; normal close and subsequent operations flush outstanding text. Atomic JSON publication uses a private temporary file, file sync, rename and directory sync. Existing FQ-005 drafts acquire an identity without changing committed schema. On save, finding.json is durably written before draft.json is removed; if interrupted before publication, finding.json restores text. The draft ID prevents late autosave from overwriting a different occurrence. The last unacknowledged edits are not guaranteed after abrupt termination.

Capture uses bounded nonblocking stdout and a five-minute deadline; the explicit cancel flag applies until publication begins. Only the launched child is terminated/reaped; the application never kills unrelated Flameshot processes. A provider returning no bytes with successful exit or an acknowledged explicit cancellation is cancellation; unknown nonzero status remains an error with no new evidence. Ubuntu compositor behavior and daemon-backed Flameshot cancellation require manual testing.

On initial load and explicit reload, a blocking worker validates all registered sessions, finding metadata and actual decoded PNG dimensions. Interrupted .tmp-UUID, .pending-UUID and .discarded-UUID artifacts are moved to private same-filesystem .recovery directories for manual inspection; unknown files are not deleted. Empty interrupted drafts are preserved as well. No recovery operation replaces canonical data from an ambiguous artifact. An unregistered orphan output folder without registry linkage cannot be identified safely and is left untouched. Recovery can show unaffected projects/history when a project is inaccessible, but writes remain blocked globally until successful reload because the one-active-session invariant cannot otherwise be proven. Metadata checks also run during ordinary operations; full PNG decoding occurs only on recovery and finding save. The trusted local Linux filesystem assumption remains in force.

No new broad filesystem or shell IPC is granted. Two native commands cover draft autosave and explicit cancellation; the local main window receives only the additional event-listen/unlisten and window-destroy permissions necessary for close interception. No report, edit/delete workflow, image preview, global shortcut or CD is implemented here.
