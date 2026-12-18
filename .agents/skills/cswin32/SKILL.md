---
name: cswin32
description: "Configure, generate, inspect, and verify Win32 P/Invoke bindings with Microsoft.Windows.CsWin32 in WinUI 3 + NativeAOT projects. Use when adding, modifying, or debugging Win32 APIs, window subclassing, low-level hooks, input injection, or DPI/display interop in AutoClicker."
---

# CsWin32 Interop Harness

Use this workflow whenever adding, changing, or troubleshooting Win32 APIs via `Microsoft.Windows.CsWin32` in `AutoClicker`.

## Source-of-Truth Files

- **`src/AutoClicker.Win32/NativeMethods.txt`** — One Win32 symbol per line (functions, structs, enums, delegates, constants, COM interfaces). Use `//` for comments.
- **`src/AutoClicker.Win32/NativeMethods.json`** — Generator options (`$schema: https://aka.ms/CsWin32.schema.json`, `wideCharOnly: true` so only Unicode `W` entrypoints are emitted).

## Inspecting Generated Bindings (Verification Loop)

Never guess CsWin32 parameter types, struct layouts, or safe-handle names. Emit the compiler-generated files into `obj\generated` (git-ignored) and read the exact C# signatures:

```powershell
dotnet build .\src\AutoClicker.Win32\AutoClicker.Win32.csproj -p:EmitCompilerGeneratedFiles=true -p:CompilerGeneratedFilesOutputPath=obj\generated -m:1 -nr:false --no-restore
Get-ChildItem .\src\AutoClicker.Win32\obj\generated\Microsoft.Windows.CsWin32 -Recurse -Filter *.cs
```

Search for a generated symbol before writing calling code:

```powershell
Select-String -Path .\src\AutoClicker.Win32\obj\generated\Microsoft.Windows.CsWin32\**\*.cs -Pattern "GetDpiForWindow|SendInput|SetWindowsHookEx"
```

## WinUI 3 + NativeAOT Guardrails

1. **Declare in `NativeMethods.txt`, don't hand-roll `[DllImport]`/`[LibraryImport]`** unless CsWin32 cannot express a signature.
2. **Keep `wideCharOnly: true`** in `src/AutoClicker.Win32/NativeMethods.json` — avoids ANSI (`A`) overload ambiguity and unnecessary codegen.
3. **Marshaling mode**: `AutoClicker` currently keeps default marshaling (`allowMarshaling` omitted / `true`) because `MouseService` and `HotkeyService` pass managed delegates (`HOOKPROC`, `SUBCLASSPROC`) and `UnhookWindowsHookExSafeHandle`. If you ever switch `allowMarshaling` to `false` (for pure blittable/function-pointer AOT interop), migrate hook/subclass callbacks to `[UnmanagedCallersOnly]` function pointers first.
4. **Errors**: Call `Marshal.GetLastPInvokeError()` (never `Marshal.GetLastWin32Error()`).
5. **Handle & delegate lifetimes**:
   - Dispose generated `SafeHandle` wrappers (`UnhookWindowsHookExSafeHandle`) in `finally` / `Dispose()`.
   - Keep managed hook delegates alive with `GC.KeepAlive(...)` until after hooks are unhooked.
   - Clean up window subclasses and hotkeys in both `WM_NCDESTROY` and `IDisposable.Dispose()`.
6. **Analyzer & code-style compliance**:
   - Inspect or explicitly discard `BOOL`/`uint` Win32 return values (`CA1806` / `IDE0058`).
   - Avoid Win32 Hungarian parameter names in C# methods (`windowHandle` instead of `hWnd`).
   - Verify with `dotnet format analyzers .\AutoClicker.slnx --verify-no-changes --severity info --no-restore` and `dotnet build .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj --configuration Release -p:Platform=x64 --no-restore`.

## Common CsWin32 Errors & Fixes

| Error | Cause | Fix |
|---|---|---|
| `CS0117`: `PInvoke` does not contain definition for `X` | Symbol missing from `NativeMethods.txt` or wrong spelling | Add exact Win32 symbol to `src/AutoClicker.Win32/NativeMethods.txt` and rebuild |
| `CS0246`: Type/namespace `Windows.Win32...` not found | Missing `using Windows.Win32...` or symbol not listed | Emit generated files to check exact namespace (`Foundation`, `UI.Input.KeyboardAndMouse`, `UI.WindowsAndMessaging`, `UI.Shell`) |
| `CS0104`: Ambiguous reference (e.g. `HWND`, `Point`, `DispatcherQueue`) | Collision between `Windows.Win32`, `System.Drawing`, and `Microsoft.UI` | Qualify or alias the type explicitly |
| `CA1806`: Method calls `X` but does not use returned `HRESULT`/`BOOL` | Ignoring return value from `PInvoke.*` | Check the return value and throw/handle failure, or assign `_ = PInvoke.*(...)` when best-effort cleanup |
| `IL2026` / `IL3050` on Release AOT build | Reflection-based `Marshal.*` or unblittable marshaling | Inspect generated `PInvoke` signature; prefer blittable structs, `fixed` pointers, or `[UnmanagedCallersOnly]` |
| `CsWin32` ignores lines in `NativeMethods.txt` | `#` used instead of `//` for comments | Use `//` for comments in `NativeMethods.txt` |
