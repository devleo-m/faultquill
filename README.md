<div align="center">
  <img src="./assets/brand/faultquill-logo.svg" alt="FaultQuill" width="600" />

  <br/>
  <br/>

  **Capture. Annotate. Report.**

  A local-first desktop QA tool for developers who need to turn manual testing sessions into actionable, visual reports.

  <br/>

  ![Status](https://img.shields.io/badge/status-foundation-A78BFA?style=flat-square&labelColor=18171C)
  ![Platform](https://img.shields.io/badge/platform-Ubuntu-F5F3FA?style=flat-square&labelColor=35313F)
  ![License](https://img.shields.io/badge/license-MIT%20proposed-A78BFA?style=flat-square&labelColor=18171C)

</div>

---

> **Project status: desktop foundation merged; project/session workspace under validation.** The target is the maintainer's Ubuntu workstation. No supported release or performance benchmark is claimed yet.

## Why FaultQuill?

Testing an application should not require repeatedly switching between screenshot tools, image editors, text editors, and file managers. FaultQuill keeps that workflow in one place: capture a problem, annotate it, describe it, save it, and resume testing.

The initial purpose is to accelerate manual QA for Raycode and CopperLid. It is a small supporting tool, not a replacement for automated tests, an issue tracker, or a full test management platform.

## Intended workflow

1. Select a project and start a QA session (optionally naming a task or build).
2. Minimize FaultQuill and use the application under test as usual.
3. Trigger an on-demand screen capture with a desktop-wide shortcut or capture command.
4. Select and annotate the relevant region using the chosen capture tool.
5. Enter a description of the problem or requested improvement. Add optional severity and expected behavior.
6. Save the finding and immediately resume testing.
7. Repeat, then finish the session and open the generated Markdown report and its image directory.

No browser extension or modification of the application under test is required. Screen capture remains subject to operating system permissions and protected content restrictions.

## MVP scope

- Ubuntu on the maintainer's workstation; desktop applications and browser windows.
- Local projects, one active session at a time, and session recovery after restart.
- On-demand region capture, annotations, and a short finding form.
- One or more PNG evidence files per finding, with a description required before committing it.
- Automatic persistence and regeneration of a Markdown report with relative image links.
- Review, edit, delete, finalize, and reopen the session directory.
- A desktop launcher, capture shortcut, and local installation instructions.
- Offline operation, with no accounts, telemetry, AI API, cloud service, or database.

PDF, ODT, Windows, macOS, cloud synchronization, native issue-tracker integrations, automatic screen recording, and a custom annotation engine are outside the first release.

## Technical direction

| Area | Direction |
| --- | --- |
| Application | Rust core; Tauri 2 desktop shell, subject to local validation |
| UI | React, TypeScript, Vite |
| Capture | Evaluate Snipflag for reuse; independent Flameshot CLI adapter as fallback |
| Persistence | Versioned JSON metadata, PNG evidence, local filesystem |
| Reporting | Deterministic Markdown generated from canonical session data |
| Quality | Rust and frontend tests, Linux GitHub Actions CI, manual Ubuntu acceptance tests |
| Distribution | Local Ubuntu build/package first; controlled GitHub release pipeline later |

The capture strategy and exact toolchain versions will be selected after a proof of concept. Reuse existing software where appropriate; retain its license notices and avoid unnecessary forks or dependencies.

## Report layout (example)

```text
raycode/
  2026-12-13-dashboard-review-a1b2/
    REPORT.md
    session.json
    findings/
      FQ-001/
        finding.json
        evidence-01.png
      FQ-002/
        finding.json
        evidence-01.png
```

Reports remain on the machine. Keep their directories together when sharing with a reviewer; Markdown links do not embed the image bytes. Only share evidence that is authorized and reviewed for sensitive information.

## Visual identity

The approved identity is FaultQuill: a quill combined with capture-frame corners. The Obsidian palette uses `#18171C` (60%, dominant), `#35313F` (30%, secondary), and `#A78BFA` (10%, accent). Neutral foreground colors and accessible light-theme variants are allowed. SVG assets support transparent light and dark variants and a standalone icon.

## Development

The desktop foundation uses Node 22.24.0, pnpm 10.11.0 and Rust 1.100.1. Install the [Tauri Ubuntu prerequisites](https://v2.tauri.app/start/prerequisites/), then run `pnpm install --frozen-lockfile` and `pnpm tauri dev`. Run `pnpm check` and the Rust/PoC gates in `.github/workflows/ci.yml` before submitting changes. `pnpm tauri build --no-bundle` builds a local release-mode executable without a package. The workspace creates local projects and sessions, restores session metadata, and uses the Ubuntu dock to restore the minimized window. FQ-005 integrates on-demand annotated desktop capture and finding persistence using Flameshot. Restore FaultQuill from the Ubuntu dock to start a capture. Markdown report rendering remains pending FQ-007. The roadmap is the source of task ordering.

- [Architecture](docs/ARCHITECTURE.md)
- [Roadmap](ROADMAP.md)

### Contribution workflow

The default integration branch is `development`. Task branches originate from `development` and target it in pull requests. The stable branch is `master`. Only reviewed, accepted releases are promoted to the stable branch. Conventional Commits are used. The maintainer performs all Git mutations and accepts pull requests.

## License

MIT is proposed for FaultQuill's original code; the maintainer must confirm the license and copyright holder before public distribution. Third-party components remain subject to their own licenses. A separate `LICENSE` file and required notices will be added before distribution.

## Capture workflow (FQ-005)

Start an active session, click Capture screenshot, annotate in Flameshot, enter a description, optionally add up to eight images and save. Save & continue testing minimizes the application; restore it from the dock for the next capture. The current implementation stores canonical JSON findings and annotated PNGs locally. Markdown report generation and the global shortcut are not yet integrated. Test and acceptance remain required.

## Recovery workflow (FQ-006)

Draft text is saved locally after a 500 ms debounce and before ordinary desktop close and subsequent actions. Only acknowledged writes are durable; sudden termination can lose changes not yet flushed. Restore the window from the dock to request cancellation while capture is pending. Unknown nonzero Flameshot exits remain ambiguous; a five-minute timeout terminates FaultQuill's child process. Recovery validates session metadata and PNGs, preserves interrupted artifacts under private .recovery directories and exposes unavailable projects in a read-only workspace. Restore the original directories or inspect the preserved artifacts, then reload. Do not delete recovery data until reviewed. Reports, thumbnails, desktop-wide shortcut and packaging remain pending.
