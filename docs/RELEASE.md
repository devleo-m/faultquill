# FaultQuill release process — Ubuntu amd64

Version 0.1.0 is the first intended MVP release. No automatic publication, signing, updating, or Windows/macOS support is introduced. The maintainer controls all branch operations, tags and publication.

## 1. Candidate acceptance

Build the Rust release utility first with `cargo build --manifest-path tools/qa/Cargo.toml --release --locked --bin fq-release`. Run the full CI and follow [Ubuntu QA](QA-UBUNTU.md) using synthetic data and a representative real QA session. Record exact environment, actual performance and manual results. Build the package with `pnpm tauri build --bundles deb`; inspect it with `tools/qa/target/release/fq-release verify-deb path/to/actual.deb 0.1.0`. Build the candidate assets locally with `tools/qa/target/release/fq-release stage-release 0.1.0 /tmp/fq-release-candidate-0.1.0` (output must not exist). Inspect notices archive, record licensing review and resolve obligations. Fill [release acceptance](RELEASE-ACCEPTANCE.md), set APPROVED only after evidence exists. Re-run relevant tests if functional code changes; no fabricated measurements. The staging command requires installed frozen frontend deps and the desktop package already built. It is an automation helper, not part of the app.

## 2. Stable promotion and tag

Submit FQ-009 to development. Require green CI. Commit the completed QA/acceptance records to development and review them. Open a separate development → master PR; do not merge it until the quality gate passes. After merge, confirm master CI success and no unreviewed changes; create an annotated v0.1.0 tag on that accepted master commit. The tag, Cargo, package.json, Tauri config and .deb versions must match. Never reuse or move a published tag. Protect master and v* tags with repository rules if available.

The tag-driven workflow validates tag format, master ancestry and approval record, calls the same CI workflow with read-only repository permission, then passes a verified artifact to a separate job with contents:write. That job creates an unpublished GitHub Release draft, never publishes and never overwrites an existing release. If it fails, inspect logs and existing draft before retrying. Never delete or move a published tag to repair a build. A failed unpublished tag is handled by the maintainer with an explicit corrected version/release plan. CI artifacts expire after 14 days; release drafts are separate.

## 3. Verify and install

Download FaultQuill_0.1.0_amd64.deb, FaultQuill_0.1.0_notices.tar.gz, LICENSE and SHA256SUMS from the same trusted GitHub draft/release. Run `sha256sum -c SHA256SUMS` from that directory. A checksum detects corruption or mismatch, not authenticity independently of the trusted release source. Install on supported Ubuntu amd64 with `sudo apt install ./FaultQuill_0.1.0_amd64.deb`. Start FaultQuill from the menu, create a project and active session. Configure an Ubuntu custom shortcut for `/usr/bin/faultquill --capture` (suggested Ctrl+Alt+Shift+F). FaultQuill must already be open. Use the manual capture button if the shortcut fails; Wayland behavior depends on compositor permissions. Test the exact draft artifact before publishing. Share only REPORT.md and findings/ together; do not share .draft or .recovery.

Remove with `sudo apt remove fault-quill`; remove the custom keyboard shortcut manually. Preserve user data and back up before reinstalling. The package does not intentionally remove user-selected output directories or app-data. Verify this on the workstation rather than assuming it.

## 4. Manual publication

Review the GitHub draft, assets, version, checksum, license notices, documented limitations and actual installation results. Publish via GitHub Releases only after approval. Record the release URL and asset SHA-256 in the acceptance record or a follow-up documentation commit. If a release needs correction, prepare a new version, run the same gates and publish a new tag; do not silently replace released artifacts.
