# AutoClicker (Rust + GPUI) — Agent Instructions & Harness

This workspace is the cross-platform **Rust + GPUI** migration of AutoClicker, cleanly separating platform backends for **Windows (Win32)** and **Linux (Wayland)**.

> [!NOTE]
> The legacy C# / .NET 11 / WinUI 3 app still lives at the repository root (`src/`, `tests/`) during migration. Keep changes isolated to `rust/` unless explicitly migrating shared assets or CI.

## Architecture Principles

1. **Platform-agnostic core (`crates/autoclicker-core`)**:
   - Click configuration, interval + random offset math, repeat loop (`AutoClickEngine`), settings model/validation/JSON persistence, i18n (`en-US`, `vi-VN`, `zh-CN`), theme mode (`System`/`Light`/`Dark`), and release version parsing.
   - Define platform traits only here: `MouseBackend`, `HotkeyBackend`, `LocationPickerBackend`, `WindowHelper`, `ProcessMemory`.
   - Zero `#[cfg(windows)]` or `#[cfg(target_os = "linux")]` OS-specific API calls inside core logic.
2. **Strict backend isolation**:
   - `crates/autoclicker-platform-win32` (`#[cfg(windows)]`): Win32 via `windows` crate (`SendInput`, `SetCursorPos`, `GetCursorPos`, `GetSystemMetrics`, `RegisterHotKey`/`UnregisterHotKey`, `SetWindowsHookEx` LL hooks, `GetDpiForWindow`, `SetProcessWorkingSetSizeEx`).
   - `crates/autoclicker-platform-wayland` (`#[cfg(target_os = "linux")]`): Wayland virtual pointer (`wlr-virtual-pointer-unstable-v1` / `ext-virtual-pointer` or `uinput`/`evdev` fallback), global hotkey (`ashpd` `GlobalShortcuts` portal and/or `evdev` fallback), and location picker overlay / layer-shell.
3. **Thin GPUI desktop app (`crates/autoclicker-desktop`)**:
   - Built with `gpui` (from `zed-industries/gpui`) and optionally `gpui-kit` components (`longbridge/gpui-kit`).
   - Owns UI views, theming, i18n wiring, and dispatches work to `autoclicker-core` using GPUI entities and async executor.
4. **Standalone updater (`crates/autoclicker-updater`)**:
   - Port of `src/AutoClicker.Updater` (wait for PID exit, safe zip extraction with path-traversal check, retry loop, SHA-256 verification).

## Reference Docs (Fetched Upstream)

- [zed-gpui-AGENTS.md](docs/gpui-reference/zed-gpui-AGENTS.md) — Zed GPUI contributor/agent conventions
- [platform-backends.md](docs/gpui-reference/platform-backends.md) — How GPUI structures platform backends
- [rust-design.md](docs/gpui-reference/rust-design.md) — GPUI Rust API & design guidelines
- [gpui-kit-AGENTS.md](docs/gpui-reference/gpui-kit-AGENTS.md) — GPUI Kit component framework rules
- [migration-analysis.md](docs/migration-analysis.md) — Complete WinUI 3 → Rust/GPUI migration map

## Installed GPUI Skills (`rust/.agents/skills/`)

Load the relevant `SKILL.md` on demand before writing GPUI code:

| Skill | Source | Purpose |
| :--- | :--- | :--- |
| `gpui-fundamentals` | `cnwzhu/gpui-skills` | Core GPUI concepts, render cycle, context types |
| `gpui-init` | `cnwzhu/gpui-skills` | Project initialization and Cargo workspace setup |
| `gpui-elements` | `cnwzhu/gpui-skills` | Flexbox layout and built-in GPUI elements |
| `gpui-styling` | `cnwzhu/gpui-skills` | Tailwind-like styling utilities and theming |
| `gpui-entities` | `cnwzhu/gpui-skills` | Application state management with `Entity<T>` |
| `gpui-actions` | `cnwzhu/gpui-skills` | Keyboard shortcuts, actions, and focus handling |
| `gpui-async` | `cnwzhu/gpui-skills` | Async tasks with GPUI foreground/background executors |
| `gpui-patterns` | `cnwzhu/gpui-skills` | Common UI patterns (forms, modals, lists, toggles) |
| `gpui-code-quality` | `cnwzhu/gpui-skills` | Idiomatic GPUI code quality checks |
| `gpui-testing` / `gpui-test` | `cnwzhu` / `zed-industries/gpui` | GPUI unit/UI testing patterns (`#[gpui::test]`) |
| `gpui-troubleshooting` | `cnwzhu/gpui-skills` | Diagnosing common GPUI compile/borrow errors |
| `gpui-kit` | `longbridge/gpui-kit` | Using GPUI Kit components |
| `gpui-kit-design-guides` | `longbridge/gpui-kit` | Visual & UX design conventions for GPUI Kit |

## Verification Gate (Once `Cargo.toml` Exists)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

On Windows, also verify `autoclicker-platform-win32`. On Linux, also verify `autoclicker-platform-wayland`.
