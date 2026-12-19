---
trigger: glob
glob: "src/AutoClicker.Win32/**"
description: Guardrails for Win32 P/Invoke, Microsoft.Windows.CsWin32, unsafe code, and NativeAOT safety in AutoClicker.Win32.
---

# Win32 Interop & CsWin32 Rules (`src/AutoClicker.Win32`)

- **Use `Microsoft.Windows.CsWin32` first**: Declare required Win32 functions, structs, and constants in `src/AutoClicker.Win32/NativeMethods.txt` (`NativeMethods.json` enforces `wideCharOnly: true`). Do not hand-write `[DllImport]` or `[LibraryImport]` unless CsWin32 cannot express the signature.
- **Inspect generated bindings before calling**: Run `.\scripts\emit-cswin32.ps1` (or `.\scripts\emit-cswin32.ps1 -Symbol <name>`) to verify the exact generated P/Invoke signature and parameter types before writing call sites.
- **Read the CsWin32 skill**: Follow `.agents/skills/cswin32/SKILL.md` for NativeAOT-safe marshaling, window subclassing, low-level hooks, input injection, and DPI interop.
- **Memory, handle, and delegate lifetime**:
  - Keep unmanaged callback delegates (hooks, window procs, timers) rooted in instance fields for the full lifetime of the registration so GC never collects an active native callback.
  - Dispose `SafeHandle` and native resources deterministically (`IDisposable`), and unhook/unregister on shutdown.
  - Check Win32 return values and `Marshal.GetLastPInvokeError()` / `GetLastError` where failure matters; satisfy `CA1806` and `IDE0058` without suppressing real error checks.
- **Preserve NativeAOT compatibility**: `src/AutoClicker.Win32` compiles with `<IsAotCompatible>true</IsAotCompatible>` and `<AnalysisLevel>latest-recommended</AnalysisLevel>` — avoid reflection or AOT-incompatible marshaling.
- **Testability**: Keep logic behind interfaces (`IMouseService`, `IHotkeyService`, etc.) and expose testable helpers via `InternalsVisibleTo("AutoClicker.Win32.Tests")`.
