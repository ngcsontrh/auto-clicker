# GitHub Copilot Instructions

Follow the canonical repository instructions, WinUI 3 / NativeAOT guardrails, and build/test commands in [`AGENTS.md`](../AGENTS.md).

- Discover and load task-relevant WinUI 3 and `winapp` CLI skills from `.agents/skills/<skill-name>/SKILL.md`.
- Before emitting unverified WinUI 3 XAML or Windows App SDK APIs, verify them using `winapp find-ui` and `winapp find-api`.
- Run `.\scripts\verify.ps1` to verify builds, analyzers, and `AutoClicker.Win32.Tests`, and `.\scripts\emit-cswin32.ps1` before editing `src/AutoClicker.Win32`.
- Use `.\scripts\ui-smoke.ps1`, `winapp run`, `winapp devtools`, and `winapp ui` as the local verification harness for running, inspecting, and UI-testing `src/AutoClicker.Desktop/AutoClicker.Desktop.csproj`.
