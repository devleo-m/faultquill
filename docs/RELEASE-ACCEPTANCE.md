# FaultQuill v0.1.0 — release acceptance

Version: 0.1.0
Status: PENDING
Maintainer: PENDING
Acceptance date: PENDING
Tested candidate commit: PENDING
Ubuntu environment: PENDING
Manual QA evidence: PENDING
Performance evidence: PENDING
Third-party review: PENDING

Do not mark APPROVED until each item below has actual evidence. Record details in docs/QA-UBUNTU.md, or link a sanitized local evidence reference. Do not commit personal data, screenshots with secrets, or real client files. A second compositor is optional if unavailable; explicitly label it untested. The target Ubuntu environment must pass. If a benchmark goal is missed, investigate and record an explicit maintainer decision; do not hide failures.

- [ ] Candidate CI passes every gate, including extracted Debian contents, and all tests are green.
- [ ] Target Ubuntu installed release passes menu launch, shortcut, repeated captures, annotations/redaction, cancellation, focus, and restart checks in QA-UBUNTU.md.
- [ ] A real QA session on a browser and desktop app is completed; REPORT.md and relative PNG links work; reviewer/agent can consume the report and findings directory without recovery files.
- [ ] Draft autosave/close failure, deletion/recovery, finalized session review and report regeneration verified.
- [ ] Package installation, removal and reinstallation preserve user data; shortcut and icon verified.
- [ ] Actual CPU/RSS, capture/save median and p95, recovery/review measurements and limitations recorded.
- [ ] MIT copyright holder confirmed; dependency inventory, license texts and applicable redistribution/source/notice obligations reviewed and fulfilled before publication.
- [ ] Maintainer approves stable promotion and confirms no unresolved release-blocking defects.

After filling this record, change Status to APPROVED, commit and review it through development. The workflow verifies explicit recorded approval, not the truth of the evidence. Changes after the tested candidate must be reviewed; repeat relevant tests for any functional changes. Do not tag a release before the master CI passes.
