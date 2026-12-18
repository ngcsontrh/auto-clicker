@AGENTS.md

## Claude Code Notes

- Project-local WinUI 3, `winapp` CLI, and `cswin32` skills live in `.agents/skills/<skill-name>/SKILL.md`. Read the relevant `SKILL.md` (and its `references/` when needed) before writing WinUI 3 XAML, `src/AutoClicker.Win32` CsWin32 interop (`src/AutoClicker.Win32/NativeMethods.txt` / `NativeMethods.json`), packaging, performance profiling, or `winapp` CLI automation code.
- Run `.\scripts\verify.ps1` (build + analyzers + xUnit v3 tests) as the canonical verification gate, and `.\scripts\doctor.ps1` to check toolchain readiness.
- Use `winapp find-ui` and `winapp find-api` against `src/AutoClicker.Desktop` to verify WinUI 3 controls and Windows App SDK APIs, and run `.\scripts\emit-cswin32.ps1` to verify Win32 P/Invoke signatures before editing.
