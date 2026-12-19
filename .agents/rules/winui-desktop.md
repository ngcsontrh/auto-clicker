---
trigger: glob
glob: "src/AutoClicker.Desktop/**"
description: Guardrails for WinUI 3 XAML, MVVM, NativeAOT, theming, and localization in AutoClicker.Desktop.
---

# WinUI 3 Desktop Rules (`src/AutoClicker.Desktop`)

- **WinUI 3 / Windows App SDK only**: Use `Microsoft.UI.Xaml.*` and Windows App SDK APIs. Never introduce legacy UWP APIs (`Window.Current`, `Windows.UI.Popups.MessageDialog`, `Windows.UI.Xaml.*`).
- **Verify controls & APIs first**: Before authoring or editing WinUI 3 XAML or Windows App SDK calls, verify controls and member signatures with `winapp find-ui "<control>"` and `winapp find-api "<type>"`, and follow `.agents/skills/winui-design/SKILL.md`.
- **NativeAOT compatibility**:
  - Prefer compiled `{x:Bind}` over reflection-based `{Binding}` in XAML.
  - Use source-generated `System.Text.Json` `JsonSerializerContext` for JSON serialization (such as `AppSettings` / `SettingsService`).
  - Avoid runtime reflection, dynamic code generation, or trimming-unsafe DI/serialization patterns.
- **No Win32 interop in Desktop**: Keep `src/AutoClicker.Desktop` free of `Microsoft.Windows.CsWin32`, `[DllImport]`/`[LibraryImport]`, and manual `unsafe` code (`<AllowUnsafeBlocks>true</AllowUnsafeBlocks>` exists only for CsWinRT AOT source generation). Place all Win32 interop in `src/AutoClicker.Win32`.
- **MVVM & DI**: Put UI state and commands in `ViewModels/` using `CommunityToolkit.Mvvm` source generators (`[ObservableProperty]`, `[RelayCommand]`) and wire dependencies through `Microsoft.Extensions.DependencyInjection` in `App.xaml.cs`.
- **Theming, Accessibility & Localization**:
  - Use `ThemeResource` brushes (never hardcoded colors) so Light, Dark, and High Contrast themes work automatically.
  - Ensure interactive controls have accessible labels (`AutomationProperties.Name` or visible text) and keyboard navigation.
  - Keep localizable UI strings in `src/AutoClicker.Desktop/I18N/Resources*.resx` (`Resources.resx`, `Resources.vi-VN.resx`, `Resources.zh-CN.resx`) rather than scattering hardcoded text where resources are used.
