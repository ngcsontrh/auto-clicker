# Auto Clicker

[English](README.md) | [Tiếng Việt](README.vi.md) | **简体中文**

基于 WinUI 3 和 NativeAOT 构建的轻量级 Windows 自动连点器。

<p align="center">
  <img alt="Auto Clicker — 浅色主题" src="docs/images/preview-light.png" width="48%">
  <img alt="Auto Clicker — 深色主题" src="docs/images/preview-dark.png" width="48%">
</p>

## 功能特性

- **灵活间隔** — 支持小时、分钟、秒、毫秒及可选随机偏移
- **点击选项** — 左键、右键或中键；单击或双击
- **重复模式** — 指定次数或持续点击直至停止
- **点击位置** — 当前光标位置或屏幕拾取固定坐标
- **全局热键** — 使用 F1–F12 开始/停止（默认 `F6`）
- **现代界面** — 浅色/深色/跟随系统主题，支持 English / Tiếng Việt / 简体中文，内置更新检查

## 下载

前往 [Releases](https://github.com/ngcsontrh/auto-clicker/releases) 下载最新便携版（`x64` / `ARM64`）。  
支持 Windows 10 (1809+) 及 Windows 11。

## 从源码构建

需要 `Directory.Build.props` 中指定的 .NET SDK。

```powershell
.\scripts\verify.ps1
dotnet run --project .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj
```

## 许可证

[MIT](LICENSE)
