# 更新日志

本项目（**RD-EverSearch**，RD = Rust × 豆包，EverSearch = Everything 风格的文件搜索）遵循语义化版本号（`主版本.次版本.修订号`）。

## 检索修复：软链接别名索引 + 大小写不敏感（2026-12-29，版本号仍为 1.0.0）

- 修复目录符号链接 / junction 只出现链接本身、搜不到其下文件的问题：GUI 与 CLI 共用的索引构建流程新增 `expand_reparse_dirs`，对用户创建的目录链接额外展开一份「链接路径」子树，搜索同一文件时同时出现本地真实路径和软链接路径（例如 `E:\agent-resource\dou\ppt-master\SKILL.md` 与 `C:\...\.user_skills\ppt-master\SKILL.md`）
- 展开时跳过隐藏 / 系统的 Windows 兼容性 junction 与悬空链接，带环检测（自指、祖先目录、互指环）和跟随数量 / 深度上限，避免死循环与索引膨胀；目录链接条目同时保留 `DIR` 标志，GUI 可正确按文件夹打开 / 定位
- 索引缓存格式升级为 `ERSIDX02`，旧缓存自动失效并重建，避免继续使用不含软链接别名路径的旧索引
- 大小写不敏感补齐：`path:` 前缀改为不区分大小写（`PATH:` / `Path:` 与 `ext:` / `EXT:`、`is:` / `IS:` 一致），普通关键词、通配符、路径词继续走 ASCII 快路径 / Unicode 小写化匹配；新增单元测试覆盖 `PATH:`、`EXT:`、`IS:` 混合大小写
- 新增 junction 展开与环检测单元测试，`cargo test --release` 6 项全部通过；实测 CLI 重建索引后 `ppt-master` / `PPT-MASTER` 均返回本地路径与软链接路径两条结果，`PATH:E:\AGENT-RESOURCE\DOU` 也能正常命中
- 同步重建发行物：`RD-EverSearch.exe` 466,432 B、`RD-EverSearch-CLI.exe` 538,624 B、CLI zip 276,199 B（`a17042e79bc556d7596b0487301b988d986eb76163204293fc66427dbdde8124`）、`RD-EverSearch-Setup-1.0.0.exe` 758,784 B（`a70051a1e063984c08d7c2df2cc89467122c143e8e79cf9b0b0597d20256baf4`），`dist/SHA256SUMS.txt` 已更新

## 界面重做：Apple SwiftUI 视觉语言（2026-12-29，版本号仍为 1.0.0）

- 主界面按 **Apple SwiftUI / macOS Human Interface Guidelines** 规则重新设计，同时保留纯 Win32/GDI 单文件 exe 与零第三方依赖（SwiftUI 仅支持 Apple 平台，这里将其设计语言映射到现有绘制层）
- 语义色板：分组浅灰画布 `#F5F5F7` + 纯白卡片 `#FFFFFF`；主文字 `#1D1D1F`、次文字 `#6E6E73`、辅助文字 `#86868B`、分隔线 `#E5E5EA` / 边框 `#D2D2D7`；强调色改为系统蓝 `#007AFF`，就绪状态改为系统绿 `#34C759`，索引中改为系统橙 `#FF9F0A`
- 搜索框：白底圆角悬浮卡片 + 轻投影，聚焦时 2px 系统蓝描边 + 4px 浅蓝聚焦光环，灰色放大镜图标，右侧 `F5 重建` 改为灰色填充胶囊按钮
- 首页：系统蓝圆角方块 App 图标（白色放大镜 + 轻投影）、大标题、次级说明、白底胶囊示例查询（悬停蓝染 + 系统蓝文字）、各盘状态卡片（轻投影 + 语义状态点）
- 结果卡片：白卡 + 细边框 + 轻投影，当前列系统蓝描边与蓝色盘符圆角徽标；选中行改为 SwiftUI 列表样式——系统蓝圆角胶囊 + 白色文件名 + 浅蓝目录文字；悬停行为 `#F2F2F7` 圆角胶囊
- 底部状态栏：macOS 风格浅色材质底 `#FAFAFC` + 顶部分隔线；索引状态点用系统橙、就绪用系统绿；保留快捷键键帽与第二行完整路径/复制成功绿色提示
- 字号层级对齐 SwiftUI：大标题 28px 粗体、搜索文本 19px、文件名 15px 粗体、目录 13px、计数/状态 12px；中文仍由 GDI 自动回退微软雅黑
- 同步重建：`RD-EverSearch.exe` 454,144 B、`RD-EverSearch-Setup-1.0.0.exe` 746,496 B（`ed075103b191a78eedf196c347523c1a93fc10ee15874cae9a02cf46466322e9`）；CLI 未改动（zip 保持 269,791 B）；`rust-everything` 的 `ers.exe` 同步为 464,896 B 并重拍截图
- `README.md` 界面设计章节与界面预览截图更新为 SwiftUI 视觉规范；`rust-everything/README.md` 同步更新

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