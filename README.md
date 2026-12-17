<div align="center">

# NovaShell

**Fast, cohesive Windows 10/11 desktop shell suite in pure Rust**

*Launcher · Floating Island Dock · Tabbed File Manager · Task & Performance Monitor · Treemap Disk Cleaner · All-in-One Installer*

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?logo=windows)
![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green)

</div>

---

**NovaShell** is a lightweight, GPU-accelerated Windows utility and shell suite written in Rust (`egui`/`eframe` + `windows-sys` + Windows 11 DWM Acrylic/Mica backdrops). It packs a Spotlight-style launcher, floating dock/taskbar, tabbed file explorer, real-time task manager, interactive Treemap disk cleaner, control hub, and a single-executable installer — with zero Electron, zero .NET, and 100% reversible Windows changes.

## What's Inside

| Module | Size | Purpose |
|---|---:|---|
| **`novahub.exe`** | 3.93 MB | Unified control center, live theme studio (5 themes + custom accent), dock & autostart settings, suite launcher |
| **`novalaunch.exe`** | 4.67 MB | `Alt+Space` Spotlight launcher: Start Menu apps, NTFS `$MFT` / parallel file search with disk index cache, inline math calculator, system commands, web search |
| **`novabar.exe`** | 3.83 MB | Event-driven (`SetWinEventHook`) floating Island dock / Top / Bottom bar with pinned apps, live windows, CPU/RAM readout, clock & power menu |
| **`novafiles.exe`** | 4.30 MB | Multi-tab file manager with clickable breadcrumbs, List/Grid views, image & code preview pane, multi-threaded copy/move, Recycle Bin & ZIP compress/extract |
| **`novatask.exe`** | 4.02 MB | Process manager (grouped/flat, EcoQoS efficiency mode, kill confirmation), live CPU/Memory/Network/Disk sparklines + per-core grid, reversible Startup manager |
| **`novaclean.exe`** | 4.65 MB | Interactive Treemap disk analyzer (NTFS `$MFT` when elevated, parallel walk fallback), largest-files view & safe cache/temp/browser/Recycle Bin cleaner |
| **`novasetup.exe`** | 28.86 MB | Single standalone installer embedding all 6 modules: Express install, **Try without installing**, CLI (`--install`, `--uninstall`, `--try`) & full rollback |

## Highlights & Performance

- **Fast startup:** Warm window initialization measured at **39 ms** (`novabar`), **41 ms** (`novalaunch`), **127 ms** (`novafiles`) on Windows 11 x64 (`x86_64-pc-windows-gnu`, `fat` LTO release profile).
- **Low idle overhead:** `novabar` listens to Win32 `SetWinEventHook` window events instead of polling `EnumWindows`, and uses `SendMessageTimeoutW` (`SMTO_ABORTIFHUNG`) so hung third-party windows never stall the bar.
- **Instant keystroke search:** `novalaunch` caches indexed paths to `%LOCALAPPDATA%\NovaShell\index.cache` and uses `O(N)` partial selection (`select_nth_unstable_by_key`) for top results.
- **Unified live theming:** Switch between **Graphite**, **Alabaster Light**, **Nordic Slate**, **Rosewood**, and **Phosphor Mono** (or custom accent colors) in `NovaHub` — every running NovaShell window hot-reloads within ~1 second.
- **Bilingual UI:** Built-in Vietnamese (`Tiếng Việt`) and English (`English`) toggle.
- **Safe & reversible:** Runs cleanly alongside Windows Explorer by default; optional taskbar hiding automatically restores `Shell_TrayWnd` on exit or via `novasetup.exe --uninstall`.

## Keyboard Shortcuts

- **`Alt + Space`** (`NovaLaunch`): Toggle launcher, `↑`/`↓` or `Tab` navigate, `Enter` open, `Ctrl+,` or gear icon jumps straight to System Settings/Defaults, `Ctrl+Shift+Enter` run as admin, `Alt+1..9` quick launch, `Esc` hide.
- **`NovaFiles`**: `Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+L` edit path, `Alt+Left`/`Alt+Right` or mouse back/forward, `F2` rename, `Del` Recycle Bin, `Ctrl+C/X/V/A`, `F5` refresh.
- **`NovaTask`**: `Del` end selected process (with confirmation).

## Project Structure

```text
├── Cargo.toml                  # Workspace & fat-LTO release profile
├── crates/
│   ├── common/                 # Shared config, 5 themes, Segoe Fluent glyphs, DWM/Win32, NTFS $MFT reader, math eval
│   ├── novahub/                # Control center & theme studio
│   ├── novalaunch/             # Alt+Space launcher + index cache
│   ├── novabar/                # Event-driven floating dock / taskbar
│   ├── novafiles/              # Multi-tab file manager + preview + ZIP
│   ├── novatask/               # Process & performance monitor + startup manager
│   ├── novaclean/              # Treemap disk analyzer + safe cleaner
│   └── novasetup/              # Single-EXE installer & uninstaller
└── scripts/
    └── build-all.ps1           # Release build + bundle into target/release/novasetup.exe
```

## Build & Install

Requirements: Windows 10/11 x64 and Rust stable (`1.88+`, tested on `rustc 1.100.1`).

```powershell
# Run workspace tests
cargo test --workspace

# Build all 6 release binaries + bundle into single installer (target\release\novasetup.exe)
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Install silently or via GUI:

```powershell
# GUI installer (Install / Try without installing / Uninstall & Rollback)
.\target\release\novasetup.exe

# CLI install, full auto setup, apply system defaults, or full restore
.\target\release\novasetup.exe --auto                  # install + autostart + system defaults + UAC prompt + launch
.\target\release\novasetup.exe --install --set-defaults
.\target\release\novasetup.exe --set-defaults-admin   # elevates to also redirect taskmgr.exe (Ctrl+Shift+Esc)
.\target\release\novasetup.exe --restore-defaults
.\target\release\novasetup.exe --uninstall

# Emergency taskbar restore if needed
.\target\release\novabar.exe --restore
```

## License

Dual-licensed under MIT or Apache-2.0.
