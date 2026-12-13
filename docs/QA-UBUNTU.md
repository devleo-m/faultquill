# FQ-008 — Ubuntu acceptance and measurement

Status: **not executed on the maintainer's workstation**. Record real evidence below; do not replace missing measurements with estimates. Use synthetic data, a dedicated output directory outside the source repository, and a release build. Back up real sessions and app-data before installing. No screenshots containing sensitive information should be committed.

## Environment

Record Ubuntu release (`lsb_release -ds`), architecture (`uname -m`), desktop (`XDG_CURRENT_DESKTOP`), display server (`echo "$XDG_SESSION_TYPE"`), monitor count/resolution/scaling from Settings, Flameshot version (`flameshot --version`), Rust/Node/pnpm versions, package version and SHA-256, and free disk space. Record X11 and Wayland independently; if only one is available, mark the other untested. On Wayland, screenshot permission prompts, focus and compositor behavior are desktop-dependent.

## Install and shortcut

1. Run the mandatory gates and build the `.deb` as described in the implementation guide. Inspect `dpkg-deb --info` and `dpkg-deb --contents`; confirm the package and binary names. Install with `sudo apt install ./path/to/faultquill_VERSION_ARCH.deb` (use the actual artifact path). Flameshot and xdg-utils are declared runtime dependencies. Do not use sudo to launch the application.
2. Open FaultQuill from the application menu. Start a synthetic session. Confirm the UI reports shortcut listener available. From a terminal, run `/usr/bin/faultquill --capture` (verify with `command -v faultquill`). A zero exit only indicates the fixed request was delivered to the local socket; it does not prove a capture was saved.
3. On Ubuntu GNOME: Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts → Add. Name: FaultQuill Capture. Command: `/usr/bin/faultquill --capture`. Suggested keys: Ctrl+Alt+Shift+F (choose a free combination). The desktop owns the binding, so it is configurable without global keyboard hooks or a new dependency. In development use the absolute path to the built binary, not `pnpm tauri dev`. Keep the running FaultQuill instance open; a closed app is not launched by the shortcut. Remove the custom shortcut manually after uninstalling.
4. Minimize FaultQuill and use the configured shortcut with another application focused. If it is not delivered or the overlay does not appear, use the existing Capture screenshot button, record the failure, and do not claim acceptance for that compositor. No forced X11 fallback, root access, or screenshot permission bypass. On a fresh login, start FaultQuill before using the shortcut.

## Manual checklist (record PASS/FAIL/NOT TESTED and evidence)

- [ ] Installed application appears in desktop menu with correct icon and launches without elevated privileges.
- [ ] Shortcut while minimized captures a browser page; no FaultQuill window appears in the evidence.
- [ ] Shortcut captures an independent desktop application; selection, annotations and redaction remain baked into saved PNG.
- [ ] Two monitor / scaled display capture (or explicitly record a one-monitor setup).
- [ ] Escape cancellation and explicit Cancel capture; no unexpected draft, previous draft remains intact. Unknown Flameshot exit is not silently treated as success. Verify daemon overlay does not survive cancellation or record limitation.
- [ ] Repeat shortcut quickly during capture, save, editing and finalization; no parallel captures or unintended mutations.
- [ ] Shortcut without an active session does not create a session or evidence; use manual UI to start one. Shortcut when app is closed fails without creating a second GUI.
- [ ] Capture multiple images, inspect them from the finding form, save and continue; focus returns to the application under test where compositor permits.
- [ ] Restart with unsaved autosaved text and images, verify reload, then save. Simulate ordinary close with failed autosave in an isolated test workspace; verify it stays open.
- [ ] Edit/delete, finalize, reopen session, verify REPORT.md and all relative links; preserve recovery artifacts. Report destination failure does not erase canonical data.
- [ ] Verify two instances cannot write same workspace. Close and reopen, ensuring the shortcut works after stale socket cleanup.
- [ ] Uninstall with `sudo apt remove fault-quill` (confirm package name with `dpkg-deb -f package.deb Package`). The user-selected QA output and app-data must remain. Reinstall the same package and verify the synthetic session reopens. Do not purge or delete user directories.

## Measurements

Run the installed release app, with the UI idle for 30 seconds first. Get the PID (`pgrep -a -x faultquill`; select the long-running GUI, not a shortcut invocation). Build the QA binary first (`cargo build --manifest-path tools/qa/Cargo.toml --release --locked`) then run `tools/qa/target/release/fq-qa measure-idle PID --seconds 30 --interval 1 > /tmp/fq-idle-visible.json`. Repeat minimized and during a representative active session idle. The tool measures aggregate RSS and one-core CPU percentage for the process tree; shared pages can be double-counted and an independent Flameshot daemon is excluded. Check `all_process_sets_stable`; repeat if false. Record independent daemon consumption separately if relevant. Do not treat summed RSS as unique memory. No idle polling was added; the shortcut worker blocks in recv.

For a session with up to 50 representative findings and approximately 1080p evidence, collect at least 20 comparable capture/save trials. Capture latency: from confirming the annotated capture in Flameshot to seeing the enabled finding form. Save latency: from clicking Save & stay to the committed finding count updating in the UI (the response includes the report write attempt). Verify separately, after each trial, that the report is current; record a report failure as a failed trial, not a successful latency measurement. Use the same timing method consistently. Use a high-frame-rate local recording of a synthetic screen or a monotonic timing method; if using manual stopwatch, record its uncertainty. Do not include time spent selecting or annotating the screenshot. Record rejected/failed trials separately; never silently remove them. Create a CSV outside the repo with header `capture_to_form_ms,save_to_report_ms`, one row per trial, and run `tools/qa/target/release/fq-qa summarize-latency /tmp/fq-latency.csv`. Record median and nearest-rank p95. Existing design goals: negligible idle CPU, capture-to-form and save/report p95 under 500 ms for the representative workload. These are targets, not guarantees. The existing 300 ms pre-capture compositor delay is excluded from capture-to-form timing (it precedes the user's confirmation); note it separately in total experience.

Measure review/reload with 1, 10 and 50 findings and note time and memory. Recovery deliberately validates all canonical sessions and does not skip integrity checks to speed up startup. Only optimize that path if measured problematic; never disable validation to pass a benchmark. Compare before/after preview memory and latency using comparable evidence; there is no claimed benchmark improvement until measured.

## Results (complete on the target workstation)

| Check | Actual result | Evidence / notes |
| --- | --- | --- |
| Ubuntu, display server and monitors | NOT TESTED | |
| Package install/reinstall/remove | NOT TESTED | |
| Global shortcut on X11 | NOT TESTED | |
| Global shortcut on Wayland | NOT TESTED | |
| Real Flameshot cancellation | NOT TESTED | |
| Idle visible/minimized CPU and RSS | NOT MEASURED | |
| Capture-to-form median/p95 | NOT MEASURED | |
| Save-to-report median/p95 | NOT MEASURED | |
| Recovery/review 1/10/50 findings | NOT MEASURED | |
| FQ-008 acceptance | PENDING | All blockers must be resolved before FQ-009 |
