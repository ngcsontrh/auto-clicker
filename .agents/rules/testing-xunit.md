---
trigger: glob
glob: "tests/**"
description: Rules for writing and running xUnit v3 tests in AutoClicker.Win32.Tests.
---

# Testing Rules (`tests/`)

- **xUnit v3 + Microsoft Testing Platform**: `tests/AutoClicker.Win32.Tests` uses `xunit.v3.mtp-v2` with `<UseMicrosoftTestingPlatformRunner>true</UseMicrosoftTestingPlatformRunner>`. Use xUnit v3 idioms and assertions.
- **Deterministic & headless-safe**: Never inject live mouse clicks, move the real cursor unpredictably, or mutate global desktop state in unit tests. Isolate Win32 side effects behind interfaces or pure calculation helpers so tests run reliably in CI and local sandboxes.
- **Analyzer & code style compliance**: Tests inherit `Nullable=enable`, `EnableNETAnalyzers=true`, `AnalysisLevel=latest-recommended`, and `EnforceCodeStyleInBuild=true` (with test-specific overrides in `tests/.editorconfig`). Keep tests warning-free.
- **Verification**: Run `.\scripts\verify.ps1` (which runs build + analyzers + `AutoClicker.Win32.Tests`) after adding or modifying tests.
