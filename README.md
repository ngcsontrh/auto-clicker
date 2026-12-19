# Auto Clicker

**English** | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md)

Lightweight Windows auto-clicker built with WinUI 3 and NativeAOT.

<p align="center">
  <img alt="Auto Clicker — Light theme" src="docs/images/preview-light.png" width="48%">
  <img alt="Auto Clicker — Dark theme" src="docs/images/preview-dark.png" width="48%">
</p>

## Features

- **Flexible interval** — Hours, minutes, seconds, milliseconds, and optional random offset
- **Click options** — Left, right, or middle button; single or double click
- **Repeat modes** — Fixed count or repeat until stopped
- **Target position** — Current cursor position or picked screen coordinates
- **Global hotkey** — Start/stop with F1–F12 (`F6` default)
- **Modern UI** — Light/Dark/System themes, English/Tiếng Việt/简体中文, built-in updates

## Download

Get the latest portable build (`x64` / `ARM64`) from [Releases](https://github.com/ngcsontrh/auto-clicker/releases).  
Requires Windows 10 (1809+) or Windows 11.

## Build from source

Requires the .NET SDK specified in `Directory.Build.props`.

```powershell
.\scripts\verify.ps1
dotnet run --project .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj
```

## License

[MIT](LICENSE)
