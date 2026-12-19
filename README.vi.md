# Auto Clicker

[English](README.md) | **Tiếng Việt** | [简体中文](README.zh-CN.md)

Ứng dụng tự động click chuột gọn nhẹ cho Windows, xây dựng bằng WinUI 3 và NativeAOT.

<p align="center">
  <img alt="Auto Clicker — Giao diện Sáng" src="docs/images/preview-light.png" width="48%">
  <img alt="Auto Clicker — Giao diện Tối" src="docs/images/preview-dark.png" width="48%">
</p>

## Tính năng

- **Chu kỳ linh hoạt** — Giờ, phút, giây, mili giây và tùy chọn độ lệch ngẫu nhiên
- **Tùy chọn click** — Chuột trái, phải hoặc giữa; click đơn hoặc click đúp
- **Chế độ lặp** — Lặp theo số lần cố định hoặc lặp đến khi dừng
- **Vị trí con trỏ** — Tại vị trí hiện tại hoặc chọn tọa độ cố định trên màn hình
- **Phím tắt toàn cục** — Bắt đầu/dừng bằng F1–F12 (mặc định `F6`)
- **Giao diện hiện đại** — Giao diện Sáng/Tối/Theo hệ thống, đa ngôn ngữ (English / Tiếng Việt / 简体中文), cập nhật trực tiếp

## Tải xuống

Tải bản portable mới nhất (`x64` / `ARM64`) tại [Releases](https://github.com/ngcsontrh/auto-clicker/releases).  
Yêu cầu Windows 10 (1809+) hoặc Windows 11.

## Build từ mã nguồn

Yêu cầu .NET SDK theo cấu hình trong `Directory.Build.props`.

```powershell
.\scripts\verify.ps1
dotnet run --project .\src\AutoClicker.Desktop\AutoClicker.Desktop.csproj
```

## Giấy phép

[MIT](LICENSE)
