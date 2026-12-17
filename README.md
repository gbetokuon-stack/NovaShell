<div align="center">

# WinRust-Structured Desktop Shell Suite

**100% WinRust repository architecture · GPU-accelerated Windows 11/Swiss UI · Reversible System Defaults · Single `plugin-launcher.exe`**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?logo=windows)
![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green)

</div>

---

Structured 100% like [Lemxy/WinRust](https://github.com/Lemxy/WinRust) (`src/`, `common/`, `ReShell/`, `plugins/*`, `payload.txt`, `build.rs`, `scripts/*`), powered by a unified GPU-accelerated `egui`/`eframe` + `windows-sys` UI with event-driven `SetWinEventHook` window tracking, NTFS `$MFT` scanning, and 100% reversible Windows defaults.

## Structure

```text
├── Cargo.toml                  # Root installer (plugin-launcher) + workspace members
├── payload.txt                 # Single list of embedded exes for build.rs & scripts
├── build.rs                    # Generates OUT_DIR/payload.rs from payload\
├── src/
│   ├── main.rs                 # PLUGINS table + CLI/GUI dispatch
│   ├── cli.rs                  # list / install / update / uninstall / rollback / try / auto
│   ├── ui.rs                   # Setup window sharing the exact install functions
│   ├── selection.rs            # Default selection, dependency linking & install plan (tested)
│   └── install/                # mod.rs, journal.rs, put.rs, search.rs, taskmgr.rs, topbar.rs, explorer.rs, du.rs, settings.rs, trial.rs
├── common/                     # winrust-common: themes, icons, MFT reader, math eval, journal parser, Win32 & sys_defaults
├── ReShell/                    # reshell.exe: topbar safety watchdog + `reshell saver on|off`
├── plugins/
│   ├── topbar/                 # Event-driven taskbar / floating Island dock (`topbar.exe`)
│   ├── rust-explorer/          # Tabbed file manager, preview pane, ZIP engine (`rust-explorer.exe`)
│   ├── rust-search/            # Standalone crate (`panic = "unwind"`): Alt+Space launcher + Ctrl+, system settings (`rs-launcher.exe`)
│   ├── rtaskmgr-win32/         # Process manager, live sparklines, EcoQoS & Startup (`rtaskmgr-win32.exe`)
│   ├── rs-du/                  # Treemap NTFS analyzer & safe cleaner (`rs-du.exe`)
│   └── rust-settings/          # Control center, live theme studio, Auto Theme/Watchdog & defaults (`rust-settings.exe`)
└── scripts/
    ├── build-plugins.ps1       # Builds workspace plugins + rust-search into payload\
    ├── build-all.ps1           # Builds plugins then embeds them into target\release\plugin-launcher.exe
    └── check.ps1               # Runs clippy (-D warnings) + tests across workspace and rust-search
```

## Build & Verify

```powershell
# Build every plugin into payload\ and bundle into target\release\plugin-launcher.exe
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1

# Run clippy (-D warnings) + all unit tests across root workspace and plugins\rust-search
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
```

## Installer CLI

```powershell
.\target\release\plugin-launcher.exe list
.\target\release\plugin-launcher.exe install all --yes
.\target\release\plugin-launcher.exe install all --dry-run --json
.\target\release\plugin-launcher.exe auto
.\target\release\plugin-launcher.exe try 15
.\target\release\plugin-launcher.exe rollback --yes
.\target\release\topbar.exe --restore
```

## License

Dual-licensed under MIT or Apache-2.0.
