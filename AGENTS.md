# Repository Notes (`AGENTS.md`)

`plugin-launcher.exe` installs and removes plugins that replace parts of Windows. User docs: `README.md`, status & plans: `ROADMAP.md`.

## Check every change

```powershell
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
powershell -ExecutionPolicy Bypass -File scripts\check.ps1 -p topbar
```

- `cargo test` alone tests only the installer's test targets. Use `--workspace` or `scripts\check.ps1`.
- `plugin-launcher` has `test = false`; testable installer logic lives in `[[test]]` targets (`selection.rs`, `install/put.rs`).
- `plugins/rust-search` is excluded from the root `[workspace]` so it keeps `panic = "unwind"`.

## Repository layout

| Path | What |
|---|---|
| `src/main.rs` | `PLUGINS` table and entry point |
| `src/install/` | Per-plugin install/uninstall + undo journal (`journal.rs`) |
| `src/cli.rs`, `src/ui.rs` | CLI and GUI sharing the same install functions |
| `common/` | `winrust-common`: themes, icons, MFT reader, math eval, journal parser, Win32 & reversible system defaults |
| `plugins/` | `topbar`, `rust-explorer`, `rust-search` (`rs-launcher.exe`), `rtaskmgr-win32`, `rs-du`, `rust-settings` |
| `ReShell/` | `reshell.exe` watchdog (`Local\winrust-reshell-watchdog`) + `saver on|off` |
| `payload.txt` | Single source of truth for embedded executables |
