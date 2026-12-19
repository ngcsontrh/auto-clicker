# AutoClicker — Agent Instructions & WinUI 3 Harness

This file is the canonical instruction and harness guide for AI coding agents working in this repository (natively discovered by Antigravity, GitHub Copilot, and OpenAI Codex, and imported by Claude Code via `CLAUDE.md`).

## Project Overview

- **App**: AutoClicker — a Windows desktop mouse auto-clicker built with **WinUI 3** and the **Windows App SDK**.
- **Solution & Projects**: `AutoClicker.slnx`, `src/AutoClicker.Desktop/AutoClicker.Desktop.csproj` (WinUI 3 + MVVM app), `src/AutoClicker.Win32/AutoClicker.Win32.csproj` (Win32 P/Invoke class library), and `tests/AutoClicker.Win32.Tests/AutoClicker.Win32.Tests.csproj` (xUnit v3 tests). Shared MSBuild properties and package versions live in `Directory.Build.props` and `Directory.Packages.props`.
- **Target Framework**: `net11.0-windows10.0.26100.0` (minimum OS `10.0.17763.0`, platforms `x86`, `x64`, `ARM64`)
- **Key Packages & Tooling**:
  - `Microsoft.WindowsAppSDK` & `Microsoft.Windows.SDK.BuildTools` (`AutoClicker.Desktop`)
  - `Microsoft.Windows.SDK.BuildTools.WinApp` (hooks `dotnet run` via `winapp` CLI for package identity / AUMID launch)
  - `CommunityToolkit.Mvvm`
  - `Microsoft.Windows.CsWin32` (`src/AutoClicker.Win32`: Win32 P/Invoke definitions in `src/AutoClicker.Win32/NativeMethods.txt` & `src/AutoClicker.Win32/NativeMethods.json`)
  - `Microsoft.Extensions.DependencyInjection`
- **Deployment / NativeAOT**:
  - `<PublishAot>true</PublishAot>` with `<OptimizationPreference>Size</OptimizationPreference>`
  - Release builds use `<WindowsPackageType>None</WindowsPackageType>` for portable unpackaged execution.

## Build, Run & Verification Harness

Use the repository PowerShell harness in `scripts/` together with the `.NET` CLI and Microsoft's `winapp` CLI (`v0.8.0+`):

- **Canonical verification gate (build + analyzers + xUnit v3 tests, matches CI)**:
  ```powershell
  .\scripts\verify.ps1
  # Release + strict warnings + CsWin32 emit + NativeAOT publish:
  .\scripts\verify.ps1 -Configuration Release -Platform x64 -TreatWarningsAsErrors -IncludeCsWin32Emit -IncludeAotPublish
  ```
- **Environment & harness doctor**:
  ```powershell
  .\scripts\doctor.ps1
  ```
- **Emit & inspect CsWin32 bindings**:
  ```powershell
  .\scripts\emit-cswin32.ps1
  .\scripts\emit-cswin32.ps1 -Symbol SendInput
  ```
- **Automated WinUI 3 UI smoke & accessibility tests (`winapp ui`)**:
  ```powershell
  .\scripts\ui-smoke.ps1 -Target local
  # Or in Windows Sandbox when available:
  .\scripts\ui-smoke.ps1 -Target sandbox
  ```
- **Run app (with WinApp debug identity)**:
  ```powershell
  dotnet run --project .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj
  # or via winapp harness:
  winapp run .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj
  ```
- **WinUI 3 / Windows API Lookup & Live Harness (`winapp` CLI)**:
  - `winapp find-ui "<control>"` — look up verified WinUI 3 XAML controls and samples before writing UI markup
  - `winapp find-api "<type>"` — verify real Windows, WinRT, and Windows App SDK APIs instead of guessing
  - `winapp devtools --help` — inspect and live-edit XAML on a running WinUI 3 instance
  - `winapp ui --help` — drive UI Automation (inspect tree, click, type, screenshot)
  - `winapp perf analyze <folder>` — inspect layout, rendering, and GC timings recorded via `winapp run . --profile <folder>`
  - `winapp package .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj` — MSIX packaging when packaged distribution is needed
- **CsWin32 Interop Harness (`Microsoft.Windows.CsWin32`)**:
  - Source-of-truth configuration lives in `src/AutoClicker.Win32/NativeMethods.txt` (symbols) and `src/AutoClicker.Win32/NativeMethods.json` (`wideCharOnly: true`).
  - Run `.\scripts\emit-cswin32.ps1` (or pass `-Symbol <name>`) before calling new Win32 APIs.
  - Read `.agents/skills/cswin32/SKILL.md` for NativeAOT, `SafeHandle`/delegate lifetime, and analyzer (`CA1806`/`IDE0058`) guardrails.

## WinUI 3 & NativeAOT Guardrails

- **WinUI 3 / Windows App SDK only**: Use `Microsoft.UI.Xaml.*` namespaces and Windows App SDK APIs. Never fall back to legacy UWP APIs such as `Window.Current` or `Windows.UI.Popups.MessageDialog`.
- **NativeAOT compatibility**:
  - Prefer compiled `{x:Bind}` over reflection-based `{Binding}` in XAML.
  - Use source-generated `System.Text.Json` `JsonSerializerContext` for JSON serialization (`AppSettings` / `SettingsService`).
  - Avoid runtime reflection, dynamic code generation, or unannotated trimming-unsafe patterns.
- **Win32 Interop**: Keep low-level Win32 interop isolated in `src/AutoClicker.Win32` (`<IsAotCompatible>true</IsAotCompatible>`). Add required Win32 APIs to `src/AutoClicker.Win32/NativeMethods.txt` so `Microsoft.Windows.CsWin32` generates AOT-safe bindings instead of hand-writing `[DllImport]`/`[LibraryImport]` unless CsWin32 cannot express a signature. Keep `src/AutoClicker.Desktop` free of `CsWin32` and manual `unsafe` code (`<AllowUnsafeBlocks>true</AllowUnsafeBlocks>` in `.csproj` is only for CsWinRT AOT source generation).

## Scoped Workspace Rules (`.agents/rules/`)

Scoped rules activate automatically by path glob or task context (progressive disclosure):

| Rule | Trigger / Scope | Purpose |
| :--- | :--- | :--- |
| `.agents/rules/winui-desktop.md` | `glob: src/AutoClicker.Desktop/**` | WinUI 3 XAML, MVVM, NativeAOT, theming, accessibility, and localization guardrails |
| `.agents/rules/win32-cswin32.md` | `glob: src/AutoClicker.Win32/**` | CsWin32 bindings (`NativeMethods.txt`), `emit-cswin32.ps1`, handle/delegate lifetime, and AOT safety |
| `.agents/rules/testing-xunit.md` | `glob: tests/**` | xUnit v3 + Microsoft Testing Platform conventions and headless-safe deterministic tests |
| `.agents/rules/verification-gate.md` | `model_decision` | Pre-completion verification gates (`verify.ps1`, NativeAOT Release publish, `ui-smoke.ps1`) |

## Installed Agent Skills (`.agents/skills/`)

Load the relevant `SKILL.md` in `.agents/skills/<skill-name>/SKILL.md` on demand:

| Skill | Use When |
| :--- | :--- |
| `winui-dev-workflow` | End-to-end WinUI 3 build, run, debug, and analyzer workflow |
| `winui-design` | Designing WinUI 3 layouts, styling, navigation, and Fluent controls |
| `winui-code-review` | Reviewing WinUI 3 C#/XAML code for correctness, NativeAOT, and pitfalls |
| `winui-devtools` | Inspecting or live-editing a running WinUI 3 visual tree via `winapp devtools` |
| `winui-ui-testing` | Writing or running automated UI tests against the app with `winapp ui` |
| `winui-packaging` | Packaging, signing, self-contained / NativeAOT / MSIX release workflows |
| `winui-setup` | Checking or repairing .NET SDK, WinApp CLI, Developer Mode, or AOT tools |
| `winui-wpf-migration` | Reference for WPF-to-WinUI 3 API/control equivalents |
| `cswin32` | Adding, inspecting, and verifying Win32 P/Invoke bindings via `Microsoft.Windows.CsWin32` |
| `winapp-find-api` | Verifying Windows/WinRT/Windows App SDK types and members via `winapp find-api` |
| `winapp-find-ui` | Finding real WinUI 3 XAML control markup and samples via `winapp find-ui` |
| `winapp-ui-automation` | UI Automation inspection and interaction via `winapp ui` |
| `winapp-performance` | Profiling WinUI 3 rendering, layout, and GC pauses via `winapp perf` |
| `winapp-manifest` | Editing `src/AutoClicker.Desktop/Package.appxmanifest` or generating icon assets |
| `winapp-identity` | Managing debug/sparse package identity and side-by-side worktrees |
| `winapp-package` | Creating MSIX packages with `winapp package` |
| `winapp-signing` | Managing dev certificates and signing binaries/MSIX packages |
| `winapp-sandbox` | Running isolated UI tests or builds in Windows Sandbox |
| `winapp-setup` | Setting up or updating `winapp` CLI toolchain dependencies |
| `winapp-troubleshoot` | Diagnosing WinApp CLI, manifest, identity, or SDK issues |
| `winapp-frameworks` | Non-WinUI framework integration reference |
| `winapp-maui` | MAUI-specific `winapp` reference (not used by this WinUI 3 app) |
