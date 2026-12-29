# 更新日志

本项目（**RD-EverSearch**，RD = Rust × 豆包，EverSearch = Everything 风格的文件搜索）遵循语义化版本号（`主版本.次版本.修订号`）。

## 修复（2026-12-29）

- 修复 CLI 交互模式输入结果编号后跳到默认桌面/文档而不是文件所在地的问题：改用 `std::os::windows::process::CommandExt::raw_arg` 把 `explorer.exe /select,"路径"` 原样传给资源管理器，不再让 `Command::arg` 二次转义引号导致 `/select` 失效
- 命令行编号定位、`:o N` 均走同一修复路径；含空格、中文路径已实测：资源管理器打开目标文件所在目录并选中该文件
- 图形版「在资源管理器中定位」已复查：`ShellExecuteW` 直接传递原始参数 `/select,"路径"`，实测同样能打开所在目录并选中目标文件，无需修改
- 重建 CLI zip：`RD-EverSearch-CLI-1.0.0-win64.zip` 269,791 B（`fedcad1cb82e85c14f947e018aee9ddc773bee2d6aac1bc231b0c8b0269623bb`），`dist/SHA256SUMS.txt` 同步更新；`rust-everything` 的 `ers-cli.exe` 同步修复

## 界面更新（2026-12-28，版本号仍为 1.0.0）

- 主界面升级为**现代卡片式 UI**：冷灰画布 `#F2F3F5` + 纯白圆角卡片，墨色 `#111827`，中性灰次级文字，强调色朱红 `#DE492B`，就绪状态点翠绿 `#16A36A`
- 顶部改为悬浮圆角搜索卡片（放大镜图标 + 原生 EDIT + `F5 重建` 胶囊，聚焦 2px 朱红描边）；聚焦/悬停/选中状态同步重做
- 结果区改为**每盘一张独立白色圆角卡片**：圆角盘符徽标、计数胶囊、当前列朱红描边与朱红徽标、墨色圆角胶囊选中行
- 首页改为居中欢迎区：放大镜徽标、标题、三枚**可点击示例查询胶囊**（`*.pdf` / `ext:png is:dir` / `-ext:tmp`）、各盘状态胶囊（绿/朱红/灰状态点）；首页自动隐藏滚动条
- 底部状态栏增加状态圆点，快捷键提示改为键帽样式胶囊；点击结果后焦点自动回到搜索框
- 安装向导同步新色板：白色圆角位置卡片 + 细线描边 + 新朱红/墨色按钮
- 结果行新增**右键菜单**：`打开文件` / `在资源管理器中定位` / `复制完整路径`（右键同时选中该行）；复制完整路径使用 Win32 剪贴板 `CF_UNICODETEXT`
- 底部状态栏升级为两行：顶部为状态圆点 + 命中统计 + 键帽提示（新增「右键 菜单」），底部为**完整路径行**——选中结果后显示完整路径，未选中时显示右键用法提示，复制成功后标签变为绿色「已复制完整路径」
- 同步重建发行物：`RD-EverSearch.exe` 453,120 B、`RD-EverSearch-Setup-1.0.0.exe` 745,472 B、CLI zip 保持 269,788 B（CLI 源码未变），`dist/SHA256SUMS.txt` 已更新；`rust-everything` 的 `ers.exe` 也同步为同一套 UI 与右键/完整路径功能（463,872 B），截图同步重拍
- `README.md` 按 GitHub 项目主页规范重写：开头明确说明项目是**基于 Rust 重写**的 Everything 替代品，重组为「界面预览 / 核心特性 / 下载与安装 / 使用方法 / 界面设计 / 工作原理与性能 / 从源码构建 / 项目结构 / 测试验证 / 已知限制 / 许可与声明」结构，补齐目录锚点、相对链接、图片和代码块语言标注，并移除本机绝对路径与内部测试目录

## [1.0.0] - 2026-12-28

首个正式发行版：在 v0.3.0 基线（当时保持原样，随后界面同步升级）基础上复制出 1.0 发行工程（仓库名与产品名统一为 **RD-EverSearch**），完成两套完全独立发行物的打包与验收。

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