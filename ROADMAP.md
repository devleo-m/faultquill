# FaultQuill — Roadmap

## Roadmap vigente — FaultQuill minimalista

| Task | Objetivo | Estado |
| --- | --- | --- |
| FQM-001 | Capturador nativo Rust/XCap | PR #26 integrada; CI verde; captura e marcação relatadas pelo fundador; escala não aceita |
| FQM-002-A | Identidade visual e tokens | PR #27 integrada |
| FQM-002-B | Widget, clique e posicionamento | PR #29 integrada; backend X11/XWayland e ancoragem testados pelo fundador no Ubuntu/GNOME; Wayland puro NOT TESTED |
| FQM-002-C | Overlay de captura e escala correta | PR #30 integrada; captura em tela cheia relatada pelo fundador como funcionando; outros compositores NOT TESTED |
| FQM-002-D | Formulário, notificações e QA | Implementado; gates CI: formato, lint, typecheck, 62 testes frontend, 26 testes Rust, build .deb todos verdes; manifesto build.rs corrigido (`get_capture_preview`); limpeza do overlay após `show()` falhar e após recepção do canal corrigida; QA manual pendente pelo fundador |
| FQM-003 | Exportação ZIP | Planejada (Markdown existente; ZIP não implementado) |
| FQM-004 | Instalação e uso real | Planejada |

Referência de UX: [Design System Obsidian](docs/DESIGN-SYSTEM.md).

## Histórico anterior ao redesign (não representa o escopo atual)

Status: foundation in progress. Merged code is distinct from tested and accepted code. Target: the maintainer's Ubuntu workstation.

## Development sequence

| ID | Task | Depends on | Status |
| --- | --- | --- | --- |
| FQ-001 | Project foundation documentation | — | Merged (PR #5) |
| FQ-002 | Local environment and capture proof of concept | FQ-001 | Merged (PR #6); local acceptance evidence required |
| FQ-003 | Runnable desktop foundation and CI | FQ-002 | Merged (PR #7); PR CI passed; local desktop validation reported |
| FQ-004 | Projects, sessions and basic desktop controls | FQ-003 | Merged (PR #8); CI and local acceptance required before FQ-005 |
| FQ-005 | Capture and finding workflow | FQ-004 | Implementation; local and CI acceptance pending |
| FQ-006 | Reliable persistence and recovery | FQ-005 | R2 implementation; CI and manual acceptance pending |
| FQ-007 | Markdown reports and session review | FQ-006 | Merged (PR #17); PR and development CI passed; manual acceptance pending |
| FQ-008 | Local QA, performance and packaging | FQ-007 | Merged (PRs #18–21); package CI passed; manual QA and measurements pending |
| FQ-009 | Release pipeline and MVP acceptance | FQ-008 | Implementation; CI, stable promotion and acceptance pending |

### FQ-001 — Project foundation documentation

- [x] Establish README, architecture and roadmap.
- [x] Review boundaries, brand and local-first rules.
- [x] Establish integration branch and PR workflow.
- [x] Accept documentation PR into `development`.

Acceptance: three consistent documents; no unsupported claims of implementation. No application build or CI exists yet.

### FQ-002 — Local environment and capture proof of concept

- [ ] Record Ubuntu version, architecture, desktop, X11/Wayland, monitors/scaling and installed Rust/Node/package manager versions — not formally recorded.
- [x] Evaluate Snipflag; found unsuitable — Flameshot chosen as provider.
- [x] Test Flameshot CLI output, annotation/redaction, cancellation and repeated captures via proof of concept (`tools/capture-poc`).
- [ ] Validate shortcut or Ubuntu-configured shortcut fallback on the actual workstation — pending FQ-008.
- [x] Record provider choice, known limitations and setup requirements in architecture.

Acceptance: an annotated PNG arrives through a reproducible path, cancellation does not create a finding, and both a desktop application and browser can be captured on the target environment. No full application scaffold before this decision.

### FQ-003 — Runnable desktop foundation and CI

- [x] Implement minimal Rust/Tauri + React/TypeScript scaffold.
- [x] Integrate the approved SVG identity and Obsidian theme tokens; accessible foreground and focus styles.
- [x] Lock toolchain/dependency versions; create `.gitignore`.
- [ ] Confirm license holder and add license/third-party notices — not done.
- [x] Add initial Rust/frontend tests, formatting, lint, type checking and Linux GitHub Actions CI.

Acceptance: app launches locally; all mandatory gates pass; CI is green on the PR; no capture or external service is silently enabled.

### FQ-004 — Projects, sessions and basic desktop controls

- [x] Create/select local project and output root; start/finalize one active session.
- [x] Validate identifiers and state transitions; minimize/restore application.
- [x] Introduce minimal storage boundary and canonical session metadata.
- [x] Add state and UI tests.

Acceptance: project and session can be created and reopened; invalid transitions and competing active sessions are rejected.

### FQ-005 — Capture and finding workflow

- [x] Connect Flameshot via minimal Rust boundary; hide own window before capture.
- [x] Receive annotated PNG, validate it, and open compact description dialog.
- [x] Save required description with optional severity/category/expected behavior; allow multiple images.
- [x] Handle cancellation, provider failure, duplicate triggers and preserve pending draft.
- [x] Test with fake provider (automated); real Ubuntu capture pending FQ-008.

Acceptance: capture → annotate → describe → save → resume works without manual file handling; failure does not lose earlier findings.

### FQ-006 — Reliable persistence and recovery

- [x] Implement staged commits, edit/delete recovery, one-writer policy, safe paths and versioned schema.
- [x] Recover active sessions and pending drafts after restart.
- [x] Handle malformed metadata, interrupted writes and disk/permission failures without silent data loss.
- [ ] Ensure evidence remains private and redacted originals are not kept by default — private directories implemented; Flameshot redaction behavior requires manual Ubuntu verification.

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
- [ ] Run a real QA session on a desktop application and deliver its complete evidence folder to the intended reviewer/agent.
- [ ] Verify CI, release build, installation guide and license notices.
- [ ] Approve stable promotion; publish release manually if desired.

Acceptance: maintainer uses FaultQuill for real work successfully; no mandatory gate is failing. Freeze new features and return to primary projects.

## Deferred backlog (not approved for MVP)

PDF, ODT/LibreOffice, ZIP export if needed, Windows/macOS, further Linux distributions, browser or GitHub integrations, AI APIs, recording, advanced annotation engine, cloud synchronization, public marketing and auto-updates. Reconsider only after actual usage demonstrates need.

## Delivery rules

Each task delivery must contain scope, full files or explicit removals, manual commands, tests and expected results, a Conventional Commit, source and target branches, PR title/body and actual or clearly labeled conditional PR link. The maintainer controls all Git operations. Record `implemented`, `tested`, `accepted` and `merged` independently. The assistant does not claim to have executed tests on the maintainer's machine or merged a PR without evidence.


## FQ-006-R2 acceptance

- BUG-003/004/005/006/007/008/009: autosave, capture cancellation/deadline, quarantine, evidence validation, persistent sequence, edit guards and documentation. FQ-007 retains report rendering and preview; edit/delete are already implemented. FQ-008 retains global shortcut and performance measurements. All gates and manual Ubuntu checks must pass before accepting R2.

### Testes implementados (30 Rust · 28 frontend)

Cobertura principal entregue com R2:

- Autosave debounce e flush antes de cada ação
- Restauração de texto do `draft.json` após reinício
- UUID de rascunho estável; UUID antigo rejeitado após descarte
- Artefatos `.tmp-` movidos para `.recovery` na recuperação
- Tombstone `.deleted-UUID` legado preservado em `.recovery` e ID reservado
- PNG corrompido e dimensões divergentes bloqueiam recuperação
- IDs monotônicos mantidos após exclusão + reinício
- Edição isolada: capture e finalize bloqueados; close recusado

### Testes complementares adicionados (gap analysis pós-entrega)

- **Falha de autosave no fechamento impede o encerramento** — `saveDraftText` rejeita → `event.preventDefault()` chamado (`Workspace.test.tsx`)
- **Rascunho pendente oculta controles de edição** — botões Edit/Delete não renderizados enquanto `draft_count > 0` (`Workspace.test.tsx`)
- **Descarte preserva em `.recovery`** — `.draft/` renomeado para `.recovery/discarded-{uuid}/` com evidência intacta (`findings.rs`)
- **Exclusão preserva em `.recovery`** — `findings/FQ-001/` renomeado para `.recovery/deleted-FQ-001-{uuid}/` com `finding.json` válido (`findings.rs`)

### Ainda requer verificação manual no Ubuntu

- Comportamento real do Flameshot com daemon de overlay (Escape, saída não-zero)
- Fechamento da janela Tauri (`watchWindowClose` não exercitado pelo runtime de testes)
- Redação de informações sensíveis antes de aceitar capturas


## FQ-007 implementation boundary

- FQ-006-R2: PR #15 and development CI passed; manual capture and close acceptance still require local evidence. Four complementary checks are covered by the new close-failure, pending-draft edit guard, and recovery-byte tests (one Rust test covers both discard and delete).
- FQ-007: report creation and regeneration, deterministic relative links, session review (including finalized sessions), bounded previews and open-folder action are implemented in this delivery; quality gate and manual acceptance pending. Existing edit/delete applies only to active sessions. Finalized sessions are read-only except rebuilding the derived report.
- FQ-008: global shortcut, runtime performance and desktop packaging remain in scope; do not introduce a new capture engine in FQ-007.

## FQ-008 implementation boundary

The Ubuntu desktop owns the configurable global shortcut. FaultQuill implements a private runtime socket, fixed `--capture` request, and one shared capture handler with the existing autosave and concurrency guards. Inline previews are loaded on demand. The preview decode now uses one bounded pass and a 768-pixel edge. Canonical recovery remains fully validated; further startup optimization depends on measurements. The Debian package is built and inspected by CI, but installation and real X11/Wayland behavior are manual. Complete [docs/QA-UBUNTU.md](docs/QA-UBUNTU.md) and record results before accepting this task. OBS-014/015/017 and OBS-013 are addressed in source; OBS-016 is measurement-gated; OBS-018 (overlapping but useful regression coverage) and OBS-019 (file manager launch is not a verified display) are retained as nonblocking limitations. FQ-009 remains release and acceptance only.

## FQ-009 — Release boundary

Release automation uses Rust `fq-release` and the existing QA lockfile. YAML and shell provide GitHub Actions orchestration. Reuse CI via workflow_call; verify version, amd64 Debian assets, checksums and notices; create a draft only for approved stable tags on master. Manual workstation measurements, license review, stable CI and exact draft artifact validation remain mandatory. No automatic publication. Freeze feature scope until real usage demonstrates a need.
