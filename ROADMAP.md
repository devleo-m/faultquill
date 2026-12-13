# FaultQuill — Roadmap

Status: foundation in progress. Merged code is distinct from tested and accepted code. Target: the maintainer's Ubuntu workstation. The goal is to return to Raycode and CopperLid as soon as a reliable QA workflow exists.

## Development sequence

| ID | Task | Depends on | Status |
| --- | --- | --- | --- |
| FQ-001 | Project foundation documentation | — | Merged (PR #5) |
| FQ-002 | Local environment and capture proof of concept | FQ-001 | Merged (PR #6); local acceptance evidence required |
| FQ-003 | Runnable desktop foundation and CI | FQ-002 | Merged (PR #7); PR CI passed; local desktop validation reported |
| FQ-004 | Projects, sessions and basic desktop controls | FQ-003 | Merged (PR #8); development CI passed; manual acceptance to record |
| FQ-005 | Capture and finding workflow | FQ-004 | Merged (PR #9); PR and development CI passed; manual acceptance to record |
| FQ-006 | Reliable persistence and recovery | FQ-005 | Implementation; local and CI acceptance pending |
| FQ-007 | Markdown reports and session review | FQ-006 | Pending |
| FQ-008 | Local QA, performance and packaging | FQ-007 | Pending |
| FQ-009 | Release pipeline and MVP acceptance | FQ-008 | Pending |

### FQ-001 — Project foundation documentation

- [x] Establish README, architecture and roadmap.
- [ ] Review boundaries, brand and local-first rules.
- [ ] Establish integration branch and PR workflow.
- [x] Accept documentation PR into `development`.

Acceptance: three consistent documents; no unsupported claims of implementation. No application build or CI exists yet.

### FQ-002 — Local environment and capture proof of concept

- [ ] Record Ubuntu version, architecture, desktop, X11/Wayland, monitors/scaling and installed Rust/Node/package manager versions.
- [ ] Evaluate Snipflag at a recorded revision; inspect its license and offline behavior before reusing code or running untrusted binaries.
- [ ] If unsuitable, test Flameshot CLI output, annotation/redaction, cancellation and repeated captures.
- [ ] Validate shortcut or Ubuntu-configured shortcut fallback on the actual workstation.
- [ ] Record evidence, known limitations, provider choice, license notices and setup requirements in architecture.

Acceptance: an annotated PNG arrives through a reproducible path, cancellation does not create a finding, and both a desktop application and browser can be captured on the target environment. No full application scaffold before this decision.

### FQ-003 — Runnable desktop foundation and CI

- [ ] Implement minimal Rust/Tauri + React/TypeScript scaffold (adapt proven upstream only if FQ-002 approves).
- [ ] Integrate the approved SVG identity and Obsidian theme tokens; use an accessible foreground and focus styles.
- [ ] Lock toolchain/dependency versions; create `.gitignore` including local QA outputs and secrets.
- [ ] Confirm license holder and add license/third-party notices as appropriate.
- [ ] Add initial Rust/frontend tests, formatting, lint, type checking and Linux GitHub Actions CI.

Acceptance: app launches locally; all mandatory gates pass; CI is green on the PR; no capture or external service is silently enabled.

### FQ-004 — Projects, sessions and basic desktop controls

- [ ] Create/select local project and output root; start/finalize one active session.
- [ ] Validate identifiers and state transitions; minimize/restore application; support tray or verified OS fallback.
- [ ] Introduce minimal storage boundary and canonical session metadata.
- [ ] Add state and UI tests.

Acceptance: project and session can be created and reopened; invalid transitions and competing active sessions are rejected.

### FQ-005 — Capture and finding workflow

- [ ] Connect selected provider via minimal Rust boundary; hide own window when appropriate.
- [ ] Receive annotated PNG, validate it, and open compact description dialog.
- [ ] Save required description with optional severity/category/expected behavior; allow multiple images.
- [ ] Handle cancellation, provider failure, duplicate triggers and preserve pending draft.
- [ ] Test with fake provider and real Ubuntu capture.

Acceptance: capture → annotate → describe → save → resume works without manual file handling; failure does not lose earlier findings.

### FQ-006 — Reliable persistence and recovery

- [ ] Implement staged commits, edit/delete recovery, one-writer policy, safe paths and versioned schema.
- [ ] Recover active sessions and pending drafts after restart.
- [ ] Handle malformed metadata, interrupted writes and disk/permission failures without silent data loss.
- [ ] Ensure evidence remains private and redacted originals are not kept by default.

Acceptance: integration tests cover successful and failed persistence, restart and recovery; previously committed findings remain readable.

### FQ-007 — Markdown reports and session review

- [ ] Generate deterministic `REPORT.md` after each committed finding change and on finalization.
- [ ] Include ordered descriptions, optional metadata and relative PNG links; open report folder.
- [ ] Implement review/edit/delete UI and report regeneration on failure or restart.
- [ ] Verify links with synthetic fixtures; test handing a complete session folder to a coding agent manually.

Acceptance: one report represents the whole session and its evidence; no missing links or manual image organization.

### FQ-008 — Local QA, performance and packaging

- [ ] Run automated regression tests and target Ubuntu manual checklist.
- [ ] Test at least two applications, repeated captures, cancellation, redaction, restart, shortcut, image scaling and actual monitor setup.
- [ ] Measure idle CPU/RAM and capture-to-dialog/save latency using release builds; document limits and optimize only observed bottlenecks.
- [ ] Build a local installable package and verify launch, permissions, removal and data preservation.

Acceptance: reproducible install and operation on the target workstation, documented benchmark results and no unresolved release-blocking defects.

### FQ-009 — Release pipeline and MVP acceptance

- [ ] Add restricted, tag-driven Linux release workflow, package checksums and draft release artifacts.
- [ ] Run a real Raycode or CopperLid QA session and deliver its complete evidence folder to the intended reviewer/agent.
- [ ] Verify CI, release build, installation guide and license notices.
- [ ] Approve stable promotion; publish release manually if desired.

Acceptance: maintainer uses FaultQuill for real work successfully; no mandatory gate is failing. Freeze new features and return to primary projects.

## Deferred backlog (not approved for MVP)

PDF, ODT/LibreOffice, ZIP export if needed, Windows/macOS, further Linux distributions, browser or GitHub integrations, AI APIs, recording, advanced annotation engine, cloud synchronization, public marketing and auto-updates. Reconsider only after actual usage demonstrates need.

## Delivery rules

Each task delivery must contain scope, full files or explicit removals, manual commands, tests and expected results, a Conventional Commit, source and target branches, PR title/body and actual or clearly labeled conditional PR link. The maintainer controls all Git operations. Record `implemented`, `tested`, `accepted` and `merged` independently. The assistant does not claim to have executed tests on the maintainer's machine or merged a PR without evidence.

## Review observations

- FQ-006: OBS-001, OBS-002, OBS-003 (blocking work moved off the UI thread; measurement in FQ-008), OBS-007 through OBS-011. Unknown provider nonzero exits require workstation verification; do not silently reinterpret them as success.
- FQ-007: OBS-012 (evidence preview) and deterministic Markdown reports.
- FQ-008: OBS-003/004/005/013 (performance measurements, history efficiency, second-instance UX and global capture shortcut).
- OBS-006: documentation updated continuously.
