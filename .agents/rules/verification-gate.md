---
trigger: model_decision
description: Apply before finishing code changes, builds, packaging, or PRs in AutoClicker to run the required verification harness gates.
---

# Verification & Completion Gate

- **Standard code changes**: Run `.\scripts\verify.ps1` and confirm zero build/analyzer errors and all `AutoClicker.Win32.Tests` passing before concluding the task.
- **NativeAOT / Release / P/Invoke / Serialization changes**: Run the strict release gate:
  ```powershell
  .\scripts\verify.ps1 -Configuration Release -Platform x64 -TreatWarningsAsErrors -IncludeCsWin32Emit -IncludeAotPublish
  ```
- **WinUI 3 UI changes**: When an interactive desktop or Windows Sandbox is available, run `.\scripts\ui-smoke.ps1 -Target local` (or `-Target sandbox`) to verify startup, visual tree, and accessibility smoke checks.
- **Keep working tree clean**: Never commit build artifacts (`bin/`, `obj/`, `src/AutoClicker.Win32/obj/generated/`), temporary `.msix` packages, dev certificates, or ad-hoc screenshots.
- **Toolchain issues**: If `dotnet`, `winapp`, or NativeAOT tooling fails unexpectedly, run `.\scripts\doctor.ps1` first to diagnose environment prerequisites.
