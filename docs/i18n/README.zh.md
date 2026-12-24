<p align="center">
  <img src="../../assets/banner.svg" alt="Lite Browser Banner" width="100%" />
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <b>中文</b> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**Lite Browser** 是一款基于 **Rust**（`wry` + `tao`）和 **WebView2** 的开源超轻量级 Windows 浏览器，通过三级标签页管理（`Live` / `Suspended` / `Sleeping`），在打开 20 个标签页时将内存控制在 **500 MB** 以下。

## 核心功能
- **三级内存管理：** `Live` / `Suspended` / `Sleeping`，支持一键释放后台内存（`Panic Trim`）和 `Private Working Set` 监控。
- **内置广告拦截：** `adblock-rust` 集成 **EasyList** 与 **EasyPrivacy**。
- **多线程分段下载器（`Ctrl+J`）：** 4–8 连接并发、`.lite-part` 断点续传、`SHA-256` 校验及角落通知。
- **双重下载防护：** 下载前拦截危险后缀/双后缀及 `BiDi` 伪装字符 + 下载后调用 **Windows Defender (`MpCmdRun.exe`)** 自动删除威胁。
- **隐私与效率：** 无痕标签页（`Ctrl+Shift+N`）、权限提示条、`HTTPS-Only`、追踪参数清理、`Ctrl+K` 快捷切换、`PDF` 导出及 Chromium/Edge 扩展加载。
- **静默更新提醒：** 启动时检查一次 GitHub Releases，不发送任何用户数据。

## 通过 PowerShell 下载运行
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## 从源码构建
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## 许可与声明
- 双重许可：**`MIT OR Apache-2.0`**。
- 独立开源项目，与 **Microsoft** 和 **DuckDuckGo** 无隶属关系。
- 详见 [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md)。
