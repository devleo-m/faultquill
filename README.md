<div align="center">
  <img src="./assets/brand/faultquill-logo.svg" alt="FaultQuill" width="600" />
  <p><strong>Capture evidence. Document findings. Share reports.</strong></p>
  <p>A local desktop reporting tool for Ubuntu, built with Rust, Tauri, and React.</p>
  <p><strong>Version 1.0.0</strong> · Ubuntu amd64 · MIT License</p>
  <p>
    <a href="https://github.com/devleo-m/faultquill/releases"><strong>Download for Ubuntu (.deb)</strong></a>
    · <a href="#installation">Installation instructions</a>
  </p>
</div>

## Overview

FaultQuill helps developers, QA engineers, and product teams document issues while working in desktop applications and browsers. A floating widget provides access to native screenshot capture, image annotation, and written observations. When the report is ready, a single export produces a PDF for reading, an editable ODT document, and a ZIP archive containing Markdown and image evidence.

Reports are processed locally. The application requires no account, cloud service, or external API. PDF conversion uses LibreOffice Writer installed on the same machine.

The functional scope of the 1.0.0 MVP is complete. Stable distribution remains subject to the repository's release acceptance and publication process.

## Features

| Capability | Behavior |
| --- | --- |
| Floating widget | Stays accessible alongside other applications; hovering opens the action menu. |
| Native capture | Captures the screen through Rust/XCap, with region selection and red rectangle annotations. |
| Written observations | Adds a title and description, with or without a screenshot. |
| Persistent report draft | Stores saved observations locally so an active report can be resumed after restart. |
| Three-format export | Generates PDF, editable ODT, and a ZIP containing Markdown and PNG evidence from the same report snapshot. |
| Protected publication | Stages and validates output before publishing the report folder; existing destinations are not overwritten. Export failures preserve the active draft. |
| Ubuntu startup | Registers automatic startup at user login on the first run of the installed application. |

## Installation

The distribution target is **Ubuntu amd64**, using a Debian package.

1. Open [FaultQuill Releases](https://github.com/devleo-m/faultquill/releases).
2. Under the release's **Assets**, download `FaultQuill_1.0.0_amd64.deb`, `FaultQuill_1.0.0_notices.tar.gz`, `LICENSE`, and `SHA256SUMS` into the same folder.
3. Open a terminal in that folder and run the commands below.

**Release availability:** Version 1.0.0 is prepared locally and awaiting release acceptance and publication. The download link opens the official releases page; the installer will appear there once published.

From the directory containing the downloaded release assets:

```bash
sha256sum -c SHA256SUMS
sudo apt install ./FaultQuill_1.0.0_amd64.deb
```

The package declares `libreoffice-writer` and the required native libraries as dependencies. APT resolves these dependencies; downloading packages may require network access. Running FaultQuill and generating reports are local operations.

Launch **FaultQuill** from the Ubuntu application menu without elevated privileges. On its first run, the installed `/usr/bin/faultquill` binary registers startup at user login. Development builds do not register automatic startup.

See the [installation guide](docs/INSTALL.md) for removal, reinstallation, and startup details.

## Usage

The current application labels are in Portuguese; the steps below include their English meanings.

1. Hover over the widget and select **Iniciar relatório** (Start report).
2. Select **Print** to capture the screen, choose a region, add red annotations, and confirm the image. Enter a title and description, then save the observation.
3. Select **Escrever** (Write) to add an observation without an image.
4. Repeat as needed, then select **Finalizar** (Finish) and choose an output folder.

Canceling the folder picker keeps the report active. A successful export creates:

```text
Relatorio_<UTC Unix timestamp>/
├── Relatorio.pdf
├── Relatorio.odt
└── Relatorio.zip
    ├── relatorio.md
    └── imagens/
        ├── 001.png
        └── ...
```

The ZIP entries are shown expanded for clarity; `imagens/` is present when the report includes screenshots. Markdown links refer to the images inside the archive. Extract the ZIP before reading the Markdown with its evidence. The ODT embeds its images and can be edited in LibreOffice Writer.

PDF conversion runs headlessly with an isolated LibreOffice profile and a 120-second timeout. A missing Writer installation or conversion failure produces an error and leaves the draft active.

## Platform support and limitations

- **Target:** Ubuntu on amd64. Windows, macOS, and other Linux distributions are outside the validated distribution scope.
- **Graphics:** Capture permissions, focus, widget positioning, scaling, and visibility over fullscreen windows depend on the display server and compositor. X11, XWayland, and native Wayland must be validated separately; successful use in one environment does not establish support for all configurations.
- **Export destination:** The selected filesystem must support hard links and atomic directory publication. Prefer a compatible local filesystem; network and virtual filesystems may not provide the required operations.
- **Validation:** Automated tests cover report structure and failure handling. Visual layout, desktop integration, installation, and performance require checks on the target workstation.

The founder has reported successful functional use. Environment-specific evidence and release acceptance are tracked separately in [Ubuntu QA](docs/QA-UBUNTU.md) and [release acceptance](docs/RELEASE-ACCEPTANCE.md).

## Development

### Prerequisites

- Node.js **22.24.0**, as specified in [`.node-version`](.node-version).
- pnpm **10.11.0**, as specified in [`package.json`](package.json).
- Rust **1.100.1**, with rustfmt and Clippy, as specified in [`rust-toolchain.toml`](rust-toolchain.toml).
- Linux native build prerequisites, including WebKitGTK, GTK, and capture-related development libraries. The exact Ubuntu package list used by CI is maintained in [the CI workflow](.github/workflows/ci.yml).
- LibreOffice Writer for PDF export and the real conversion test.

### Run locally

From the repository root, with the required toolchains and native libraries installed:

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

### Quality checks

```bash
pnpm check
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo fmt --manifest-path tools/qa/Cargo.toml --all -- --check
cargo clippy --manifest-path tools/qa/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path tools/qa/Cargo.toml --locked
```

`pnpm check` runs frontend formatting, linting, type checking, tests, and the production build. The real LibreOffice conversion test is excluded from the default Rust test run and must be invoked explicitly with Writer installed:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked export_bundle::tests::real_libreoffice_conversion -- --ignored --exact
```

### Build and verify the installer

```bash
cargo build --manifest-path tools/qa/Cargo.toml --release --locked
pnpm tauri build --bundles deb
tools/qa/target/release/fq-release verify-deb src-tauri/target/release/bundle/deb/FaultQuill_1.0.0_amd64.deb 1.0.0
```

The installer is generated at `src-tauri/target/release/bundle/deb/FaultQuill_1.0.0_amd64.deb`. Building the package does not install the application or publish a release.

## Repository structure

| Path | Purpose |
| --- | --- |
| `src/` | React and TypeScript interface, capture controls, native command bindings, and frontend tests. |
| `src-tauri/src/` | Rust desktop integration, native capture, draft persistence, report generators, and export publication. |
| `src-tauri/tauri.conf.json` | Desktop configuration and Debian package metadata. |
| `tools/qa/` | Rust utilities for performance measurements, package verification, and release preparation. |
| `docs/` | Installation, QA, release acceptance, and distribution documentation. |
| `.github/workflows/` | Automated quality checks and creation of unpublished GitHub Release drafts. |
| `assets/brand/` | Project branding assets. |

## Release and documentation

| Document | Purpose |
| --- | --- |
| [Installation](docs/INSTALL.md) | Install, launch, remove, and reinstall the application. |
| [Ubuntu QA](docs/QA-UBUNTU.md) | Validate desktop behavior, export results, and performance on the target environment. |
| [Release process](docs/RELEASE.md) | Prepare candidate assets, verify packages, and publish through the existing release workflow. |
| [Release acceptance](docs/RELEASE-ACCEPTANCE.md) | Record evidence and maintainer approval before stable publication. |
| [Third-party notices](docs/THIRD-PARTY-NOTICES.md) | Review dependency attribution and redistribution obligations. |

GitHub Actions runs the quality gates and package checks. The tag-driven release workflow checks CI, reports recorded acceptance status and prepares an **unpublished draft** for final review; the maintainer controls publication after approval. Automated checks do not replace manual QA or license review. Supporting documents currently include Portuguese-language content.

## License

FaultQuill's own source code is licensed under the [MIT License](LICENSE), copyright © 2026 devleo-m. Dependencies and system components retain their respective licenses; consult the [third-party notices](docs/THIRD-PARTY-NOTICES.md) before redistribution.
