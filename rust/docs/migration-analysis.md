# Migration Analysis: C# / WinUI 3 → Rust / GPUI (Win32 & Linux Wayland)

## 1. Existing Codebase Inventory

The current repository (`main` branch) is a clean, compact .NET 11 / WinUI 3 / NativeAOT desktop app with three projects:

| Current Project | Responsibility | Complexity |
| :--- | :--- | :--- |
| `src/AutoClicker.Win32` | Low-level Win32 interop via CsWin32: mouse clicking, cursor move/pos, virtual screen normalization, LL mouse/keyboard picker hooks, global hotkey (`F1`–`F12`), DPI scale helper, working-set trim | Small & well-isolated |
| `src/AutoClicker.Desktop` | WinUI 3 UI (`MainWindow`, `MainPage`), `MainPageViewModel` (818 LOC), `AutoClickEngine`, `SettingsService` (JSON), `LocalizationService` (`en-US`, `vi-VN`, `zh-CN`), `ThemeService` (`System`/`Light`/`Dark`), `UpdateService` (GitHub Releases + SHA-256) | Medium |
| `src/AutoClicker.Updater` | Standalone portable updater binary: wait for PID exit, zip extraction with path-traversal guard, retry loop | Small |
| `tests/AutoClicker.Win32.Tests` | Unit tests for `HotkeyService`, `MouseService`, `ProcessMemoryHelper`, `WindowDpiHelper` | Small |
| `tests/AutoClicker.Updater.Tests` | Unit tests for `PortableUpdateApplier`, `UpdateArguments` | Small |

### Existing Features to Preserve
1. **Interval configuration**: hours, minutes, seconds, milliseconds + optional random offset (`±random_offset_ms`, clamped to `>= 0`).
2. **Click options**: Left / Right / Middle button; Single / Double click (with `25ms` hold duration and `25ms` double-click gap, `20ms` minimum release gap in engine).
3. **Repeat modes**: fixed repeat count or repeat until stopped.
4. **Target position**: current cursor position or fixed `(x, y)` picked interactively (cancelable with `Escape`).
5. **Global hotkey**: `F1`–`F12` (`F6` default) to toggle start/stop even when unfocused.
6. **Settings persistence**: JSON config (`Settings.json` in `%LOCALAPPDATA%/AutoClicker` on Windows, `$XDG_CONFIG_HOME/autoclicker/settings.json` on Linux).
7. **Localization**: `System`, `en-US`, `vi-VN`, `zh-CN`.
8. **Theming**: `System`, `Light`, `Dark`.
9. **Auto-updater**: Check GitHub Releases (`ngcsontrh/auto-clicker`), verify `SHA256SUMS.txt`, download archive, hand off to standalone updater binary.

---

## 2. Module-by-Module Mapping

| Current (.NET / WinUI 3) | Target Rust Crate | Notes |
| :--- | :--- | :--- |
| `ClickConfiguration.cs`, `AppSettings.cs`, `AppLanguage.cs`, `AppThemeMode.cs`, `UpdateModels.cs` | `autoclicker-core` | Pure structs/enums with `serde` (`Serialize`/`Deserialize`) + `thiserror` |
| `AutoClickEngine.cs` | `autoclicker-core::engine` | Async loop with cancellation (`tokio` or `smol` / `async-channel`), monotonic clock (`std::time::Instant`) |
| `SettingsService.cs` | `autoclicker-core::settings` | `directories` crate for OS-native config path + `serde_json` |
| `LocalizationService.cs` + `.resx` | `autoclicker-core::i18n` | Lightweight static map or `fluent` / `rust-i18n` using existing `en-US`, `vi-VN`, `zh-CN` keys |
| `UpdateService.cs` | `autoclicker-core::updater_client` | `reqwest` (rustls) + `sha2` + `semver` |
| `IHotkeyService`, `IMouseService` | `autoclicker-core::platform` | Traits: `MouseBackend`, `HotkeyBackend`, `LocationPickerBackend`, `WindowHelper` |
| `MouseService.cs` (`SendInput`, `SetCursorPos`, `GetCursorPos`, `WH_MOUSE_LL`, `WH_KEYBOARD_LL`) | `autoclicker-platform-win32` | `windows` crate; keep exact virtual screen normalization formula `floor((coord - origin + 0.5) * 65536 / size)` |
| `HotkeyService.cs` (`RegisterHotKey`, `SetWindowSubclass`) | `autoclicker-platform-win32` | Dedicated message-only window (`HWND_MESSAGE`) or GPUI window handle subclass |
| `WindowDpiHelper.cs`, `ProcessMemoryHelper.cs` | `autoclicker-platform-win32` | `GetDpiForWindow`, `SetProcessWorkingSetSizeEx` |
| *(New)* Linux Wayland backend | `autoclicker-platform-wayland` | See Section 3 for protocol matrix & trade-offs |
| `AutoClicker.Updater` | `autoclicker-updater` | Small CLI binary using `zip`, path-traversal guard, atomic replace + retry |
| `MainWindow.xaml`, `MainPage.xaml`, `MainPageViewModel.cs` | `autoclicker-desktop` | GPUI views + `Entity<AppState>` + optional `gpui-kit` controls |

---

## 3. Win32 vs. Linux (Wayland) Technical Matrix

Wayland intentionally restricts global input injection, global cursor reading, and global hotkeys for security. The `autoclicker-platform-wayland` crate should isolate these differences behind a single trait surface and report clear capability/permission errors to the UI.

| Capability | Windows (`autoclicker-platform-win32`) | Linux Wayland (`autoclicker-platform-wayland`) |
| :--- | :--- | :--- |
| **Mouse Click & Move** | `SendInput` + `SetCursorPos` + virtual desk normalization | Primary: `zwlr_virtual_pointer_manager_v1` (wlroots/Sway/Hyprland/River). Fallback: `uinput` (`/dev/uinput`) or XDG `RemoteDesktop` portal (GNOME/KDE) |
| **Cursor Position** | `GetCursorPos` | Wayland does not expose global cursor coords directly → track via compositor protocol / overlay click surface / `evdev` relative tracking where supported |
| **Location Picker** | `WH_MOUSE_LL` + `WH_KEYBOARD_LL` (Esc cancel) | Fullscreen transparent `wlr-layer-shell` overlay surface (captures click coords + `Escape`) or portal-based capture |
| **Global Hotkey (`F1`–`F12`)** | `RegisterHotKey` (`MOD_NOREPEAT`) | Primary: XDG `GlobalShortcuts` portal (`ashpd`) — works on KDE/Hyprland/GNOME (when supported). Fallback: `evdev` (`/dev/input/event*`) with `input` group permission check |
| **DPI / Scale Factor** | `GetDpiForWindow` / 96.0 | Handled natively by GPUI Wayland surface scaling |
| **Memory Trim** | `SetProcessWorkingSetSizeEx` | No-op on Linux (glibc/jemalloc manages pages; optional `malloc_trim(0)`) |
| **Package / Update Format** | `.zip` portable archive | `.tar.gz` (or AppImage / Flatpak in future) |

> [!WARNING]
> On Wayland, **GNOME**, **KDE Plasma**, and **wlroots compositors** expose different protocols. Start `autoclicker-platform-wayland` with a clean internal driver enum or trait (`wlroots` vs. `portal` vs. `uinput`/`evdev`) so compositor-specific code stays modular and testable with mock drivers.

---

## 4. Recommended Migration Phases

1. **Phase 1 — Workspace Skeleton & Core**:
   - Initialize `rust/Cargo.toml` workspace with `autoclicker-core` (models, `ClickConfiguration`, `AutoClickEngine`, settings, i18n, platform traits + fake/mock backend).
   - Port unit tests for interval math, settings validation, and engine lifecycle (`cargo test`).
2. **Phase 2 — Win32 Backend (`autoclicker-platform-win32`)**:
   - Port `MouseService`, `HotkeyService`, `WindowDpiHelper`, `ProcessMemoryHelper` using `windows` crate.
   - Verify parity with existing `AutoClicker.Win32.Tests` (especially `NormalizeAbsoluteCoordinates` and button down/up sequencing).
3. **Phase 3 — Linux Wayland Backend (`autoclicker-platform-wayland`)**:
   - Implement virtual pointer injection (`zwlr_virtual_pointer_v1` first, then `uinput`/portal).
   - Implement global hotkey listener (`GlobalShortcuts` portal via `ashpd` and/or `evdev`).
   - Implement transparent layer-shell location picker with `Escape` cancel.
4. **Phase 4 — GPUI Desktop UI (`autoclicker-desktop`)**:
   - Build single-window Fluent-inspired UI with GPUI (+ `gpui-kit` if desired).
   - Wire Light/Dark/System themes, `en-US` / `vi-VN` / `zh-CN` i18n, hotkey selector, status/error banners, and location picker feedback.
5. **Phase 5 — Updater & Packaging (`autoclicker-updater`)**:
   - Port `PortableUpdateApplier` and wire `UpdateService` (`.zip` on Windows, `.tar.gz` on Linux).
   - Add GitHub Actions matrix for `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`.
