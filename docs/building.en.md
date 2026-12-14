# Developer guide

[English](building.en.md) · [Українська](building.uk.md) · [USB](protocol.md) · [Validation](validation.md)

For a ready-made package use the [installation guide](installation.en.md).

## Local tools

Use Windows x64, PowerShell, Python 3.12+, Visual Studio C++ build tools with the Windows SDK, Rust MSVC 1.100.1, and SDCC 4.6.0 with sdas8051, packihx and s51 on PATH. Run from the project root. The first Cargo run needs network access.

```powershell
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml --bin cc2540-gui
.\firmware\build_combined.ps1
python tools/check.py
.\firmware\test_combined.ps1
```

The firmware scripts share objects in build/combined402. Run the build first. The simulator checks 00 A5 markers and exports a sample stream to the Cargo example. The Windows binary is normally host/target/release/cc2540-gui.exe. Tests do not program hardware.

## GitHub Actions

CI runs on push, pull request and manual dispatch on GitHub-hosted Windows. The release workflow builds the tag from source with the same checks. Use vMAJOR.MINOR.PATCH matching firmware/combined_mode.h. Manual runs require an existing tag that resolves to the selected commit. Only publish a new version after changing version-dependent scripts and tests. Published assets are never replaced. Verify SHA256SUMS.txt and Build-report.txt before hardware testing.

The USB subset is under cc254x_sdcc_fork. Keep protocol changes synchronized between firmware/combined_usb.c and host/src/protocol.rs. Update the full dependency inventory using cargo fetch --locked in host, then python tools/notices.py --all from the root.
