# 更新日志

本项目（**RD-EverSearch**，RD = Rust × 豆包，EverSearch = Everything 风格的文件搜索）遵循语义化版本号（`主版本.次版本.修订号`）。

## [1.0.0] - 2026-12-28

首个正式发行版：在 v0.3.0 基线（`E:\R-ProjectAgent\Dou\rust-everything`，保持原样未改动）基础上复制出 `ers-1.0` 工程（仓库名与产品名统一为 **RD-EverSearch**），完成两套完全独立发行物的打包与验收。

### 新增

- **产品命名 RD-EverSearch**：名称直接表达来历与功能（RD = Rust × 豆包，EverSearch = Everything 风格的文件搜索）
  - 图形版 `RD-EverSearch.exe`、命令行版 `RD-EverSearch-CLI.exe`、安装程序 `RD-EverSearch-Setup-1.0.0.exe`
  - 窗口标题 `RD-EverSearch — 轻量文件搜索`，窗口类 `RDEverSearchMainWindowClass`，安装向导窗口类 `RDEverSearchSetupWindowClass`
  - Cargo package `rd-eversearch` / `rd-eversearch-setup`，lib crate `rd_eversearch`，bin `rd-eversearch` / `rd-eversearch-cli`
  - 快捷方式 `RD-EverSearch.lnk`，卸载登记 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RD-EverSearch`，默认安装目录 `%LOCALAPPDATA%\Programs\RD-EverSearch`
  - 索引缓存目录 `%LOCALAPPDATA%\RD-EverSearch\<盘>.idx`（旧 `%LOCALAPPDATA%\ers` 或 `%LOCALAPPDATA%\RD-FileSearch` 缓存可直接复制过来复用）
- **图形界面安装版** `dist/RD-EverSearch-Setup-1.0.0.exe`（730,112 B）：纯 Win32/GDI 安装与卸载向导，零第三方依赖
  - 默认安装到 `%LOCALAPPDATA%\Programs\RD-EverSearch`，无需管理员权限、不弹 UAC
  - 可选创建桌面 / 开始菜单快捷方式（默认都勾选）
  - 写入当前用户卸载登记（显示名 `RD-EverSearch — 轻量文件搜索`，发布者 `maple`，版本 `1.0.0`）
  - 安装完成自动启动 `RD-EverSearch.exe`；以后从快捷方式打开的都是纯图形界面工具
  - 安装目录内置 `uninstall.exe`：一键卸载程序、快捷方式、注册表项与安装目录，保留搜索索引缓存
  - 完整支持含空格路径（实测 `…\my apps\RD-EverSearch tool`），支持 150% DPI 缩放（客户区 900×630）
- **命令行版压缩包** `dist/RD-EverSearch-CLI-1.0.0-win64.zip`（269,788 B）：解压即用，含 `RD-EverSearch-CLI.exe`（526,848 B）与 `使用说明.txt`
- **两版严格隔离**：基于 Cargo feature 分别单独编译，发行版二进制不含对方任何内容
  - 新增 `src/build.rs`：抽出两版共用的 `BuildOpts` / `parse_drives` / `build_one`（静默、无 ANSI 输出）
  - `Cargo.toml`：`version = "1.0.0"`，`features = { default = ["gui","cli"], gui = [], cli = [] }`，两个 bin 设置 `required-features`
  - `src/lib.rs`：`#[cfg(feature = "gui")] pub mod gui;`、`#[cfg(feature = "cli")] pub mod cli;`
  - `src/cli.rs` 移除 GUI 帮助段与图形快捷键段；`src/sys.rs` 控制台相关 FFI 仅在 `cli` feature 下编译；`build_quiet` 仅在 `gui` feature 下编译
- **安装程序源码** `installer/`：独立 crate，内嵌 GUI-only `RD-EverSearch.exe`，不包含任何 CLI 组件
- **一键构建脚本** `scripts/build-dist.ps1`：重建 GUI-only / CLI-only / 安装程序 / `dist/` 并生成 `SHA256SUMS.txt`
- **开源与社区文档**：`LICENSE`（MITNC-1.1，Copyright (c) 2026 maple）、`ANTI-CLAUDE.md`（反克劳德声明）、`CONTRIBUTING.md`、`SECURITY.md`、本更新日志、`.gitignore`、`.gitattributes`
- 安装 / 卸载界面实测截图（`screenshots/`）

### 保持不变

- 主界面（Taste Skill 2.6 重设计的纸面 / 墨色 / 朱红 directory 工作区，按盘分列、实时搜索、键盘操作）与 v0.3.0 一致
- 零第三方依赖；MFT 枚举 + 目录遍历回退 + `%LOCALAPPDATA%\RD-EverSearch\<盘>.idx` 缓存
- 初始版 1.0 原始目录 `rust-everything` 未做任何修改

### 实测摘要

- GUI-only `RD-EverSearch.exe`：437,760 B；CLI-only `RD-EverSearch-CLI.exe`：526,848 B；安装程序：730,112 B
- 二进制字符串核查：GUI 版不含 `RD-EverSearch-CLI` / `交互命令行` / `--fresh`；CLI 版不含 `RDEverSearchMainWindowClass` / `图形窗口快捷键`；安装程序不含 `RD-EverSearch-CLI` / `交互命令行`
- zip 解压后 `RD-EverSearch-CLI.exe -V` → `RD-EverSearch 1.0.0`；查询 `screenshot` 命中 589 项、33.0 ms
- 安装向导：安装 → 安装完成；卸载向导：卸载 → 已卸载，退出后目录 / 快捷方式 / 注册表全部清除

## [0.3.0] - 2026-12-28（基线，位于 `rust-everything/`）

- 按 `design-taste-frontend` / Taste Skill 2.6 重做 GUI：纸面 `#FBFAF7` / 墨色 `#18191C` / 朱红 `#C04A2B`
- 纯 Win32 GUI（基线文件名 `ers.exe` 约 438 KB）与纯 CLI（`ers-cli.exe` 约 516 KB）双版本（1.0.0 起更名为 `RD-EverSearch.exe` / `RD-EverSearch-CLI.exe`）
- 目录遍历优化：`FindExInfoBasic` + `LARGE_FETCH` + 顶层目录多线程并行（E: 150,253 项 10.6 秒）
- 索引缓存加载 9 ms/盘；`*.pdf` 五盘 910,708 项搜索 44.1 ms