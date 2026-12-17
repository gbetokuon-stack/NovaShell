# Roadmap

## Done
- **100% WinRust-structured workspace**: root installer (`plugin-launcher.exe`) with `build.rs` + `payload.txt`, `common/` (`winrust-common`), `ReShell/`, `plugins/{topbar, rust-explorer, rust-search, rtaskmgr-win32, rs-du, rust-settings}`, and `scripts/{build-plugins, build-all, check}.ps1`.
- **Undo journal & reversible defaults**: per-plugin journal (`src/install/journal.rs`, `common/src/journal.rs`) + `common/src/sys_defaults.rs` for HKCU folder/drive handlers (`rust-explorer`), IFEO `taskmgr.exe` (`rtaskmgr-win32`), and `topbar` taskbar replacement.
- **Performance & UI polish**: GPU-accelerated Windows 11/Swiss precision UI (5 themes + Auto Light/Dark sync), `SetWinEventHook` event-driven `topbar`, cached `O(N)` partial-sort `rs-launcher` (`Alt+Space` + `Ctrl+,`), and ReShell watchdog.

## Next
- `wintools` / `photoview` / `debloat` plugins if needed.
- Signed update manifests (`ed25519`).
