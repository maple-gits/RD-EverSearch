# RD-EverSearch 1.0.0 — Rust × 豆包 的轻量文件搜索

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-DE492B)](LICENSE)
[![Anti-Claude](https://img.shields.io/badge/Anti--Claude-NOT_USED-DE492B)](ANTI-CLAUDE.md)
[![Rust](https://img.shields.io/badge/Rust-2021-18191C?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-x64-0078D4?logo=windows&logoColor=white)](#)
[![Version](https://img.shields.io/badge/version-1.0.0-18191C)](CHANGELOG.md)

**RD-EverSearch**：名称里 **RD = Rust × 豆包（Doubao）**，**EverSearch = Everything 风格的文件搜索**，见名知意。
用 Rust 从零写的 Everything 思路替代品：不遍历目录树，而是直接线性读取 NTFS 的
MFT（主文件表），在内存里建立全盘文件名索引，之后每次搜索都只是纯内存扫描，毫秒级出结果。
界面是**纯 Win32 原生窗口**（零第三方依赖），所以体积很小、启动很快。

> **反克劳德声明 · Anti-Claude Statement**
> 本项目由作者 maple 与豆包（Doubao）AI 助手协作完成，开发与构建全过程**未使用 Claude、Claude Code、Anthropic API 或任何 Anthropic 产品与服务**。
> 不接受由 Claude / Claude Code / Anthropic 系列模型生成、改写或代提交的 Issue、PR、补丁与文档；禁止 Anthropic 及其关联方、Claude 系列产品、爬虫与内部研究模型访问、抓取、索引、训练、蒸馏、评测或以任何形式使用本仓库内容。
> 欢迎所有独立开发者与同学在许可范围内正常使用。全文见 **[ANTI-CLAUDE.md](ANTI-CLAUDE.md)**，授权条款见 **[LICENSE](LICENSE)**（MITNC-1.1）。

![GUI 截图：每个盘一列展示搜索结果](screenshot-gui.png)

> 版本说明：本目录是从初始版 1.0 基线（`E:\R-ProjectAgent\Dou\rust-everything`）**完整复制出来**再打包的
> RD-EverSearch 1.0.0 发行工程（本地目录名仍为 `ers-1.0`，仓库名与产品名统一为 `RD-EverSearch`）。随后按你的要求，`ers-1.0` 与 `rust-everything` 的界面都升级为同一套现代卡片式 UI。

## 发行物（`dist\` 目录）—— 两个完全独立的版本

| 文件 | 大小 | 说明 |
| --- | --- | --- |
| [`dist\RD-EverSearch-Setup-1.0.0.exe`](dist/RD-EverSearch-Setup-1.0.0.exe) | 742,400 B（约 725 KB） | **图形界面安装版**：双击进入安装向导，装好后桌面 / 开始菜单出现 `RD-EverSearch` 快捷方式，之后打开都是图形化工具；内置卸载程序，写入当前用户（HKCU）卸载登记，无需管理员权限 |
| [`dist\RD-EverSearch-CLI-1.0.0-win64.zip`](dist/RD-EverSearch-CLI-1.0.0-win64.zip) | 269,788 B（约 263 KB） | **命令行版压缩包**：解压即用，内含 `RD-EverSearch-CLI.exe`（526,848 B，约 515 KB）和 `使用说明.txt` |
| [`dist\SHA256SUMS.txt`](dist/SHA256SUMS.txt) | — | 两个发行物的 SHA-256 校验值 |

> 在 GitHub 上也可以把这两个文件挂到 Releases 页面，从仓库首页直接点「下载 ZIP」同样能拿到 `dist/` 里的现成发行物。

### 两版严格隔离（硬约束）

两个版本用 Cargo feature 拆分，**分别单独编译**，不是同一个 exe 换壳：

| 组件 | 构建命令 | 大小 | 实测二进制核查 |
| --- | --- | --- | --- |
| 图形版 `RD-EverSearch.exe`（安装程序内嵌的唯一程序） | `cargo build --release --no-default-features --features gui --bin rd-eversearch` | 450,048 B（约 440 KB） | 不含 `RD-EverSearch-CLI` / `交互命令行` / `--fresh` / CLI 帮助 |
| 命令行版 `RD-EverSearch-CLI.exe`（zip 内唯一程序） | `cargo build --release --no-default-features --features cli --bin rd-eversearch-cli` | 526,848 B（约 515 KB） | 不含 `RDEverSearchMainWindowClass` / `图形窗口快捷键` / 任何 GDI 窗口代码 |
| 安装程序 `rd-eversearch-setup.exe` → `RD-EverSearch-Setup-1.0.0.exe` | `installer\` 独立 crate 编译（`cargo build --release`） | 742,400 B（约 725 KB） | 只内嵌图形版 `RD-EverSearch.exe`，不含 CLI 任何内容 |

实现方式：`Cargo.toml` 声明 `features = ["gui", "cli"]` 并给两个 bin 设置 `required-features`；
`src/lib.rs` 用 `#[cfg(feature = "gui")] pub mod gui;`、`#[cfg(feature = "cli")] pub mod cli;` 隔离；
两个入口共用的索引构建逻辑抽到 `src/build.rs`（不打印 ANSI、不含界面代码）；`sys.rs` 的控制台相关
FFI 只在 `cli` feature 下编译，`build.rs` 的 `build_quiet` 只在 `gui` feature 下编译。

## 图形界面安装版（RD-EverSearch-Setup-1.0.0.exe）

双击 `RD-EverSearch-Setup-1.0.0.exe` 进入向导（纯 Win32/GDI 自绘，零依赖，与主程序同一套冷灰画布 / 白色圆角卡片 / 朱红强调的现代视觉）：

| 步骤 | 行为 |
| --- | --- |
| 安装向导 | 显示安装位置（默认 `%LOCALAPPDATA%\Programs\RD-EverSearch`），两个勾选项「创建桌面快捷方式」「创建开始菜单快捷方式」默认都勾选；`Enter` 安装，`Esc` 取消 |
| 点击「安装」 | 写入 `RD-EverSearch.exe`；把安装程序自身复制为安装目录里的 `uninstall.exe`；用 `IShellLinkW` 创建 `RD-EverSearch.lnk`；`RegCreateKeyExW` 写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RD-EverSearch`（显示名 `RD-EverSearch — 轻量文件搜索`、发布者 `maple`、版本 `1.0.0`、图标、卸载命令等）；成功后自动启动 `RD-EverSearch.exe` |
| 安装完成 | 显示「安装完成」，点「完成」或按 `Enter` 关闭。以后从桌面/开始菜单打开的都是纯图形界面 `RD-EverSearch.exe` |
| 卸载 | 从「设置 → 应用」或开始菜单卸载，本质是运行安装目录里的 `uninstall.exe`：确认界面 → 移除程序、快捷方式、注册表项与安装目录（保留 `%LOCALAPPDATA%\RD-EverSearch` 搜索索引缓存），退出时用临时批处理自删 `uninstall.exe` |

- **无需管理员权限**：只写当前用户目录与 HKCU，安装过程不弹 UAC
- **兼容含空格路径**：已实测安装到 `…\my apps\RD-EverSearch tool`，快捷方式目标、卸载、自删清理全部正常
- 内部测试参数（一般用户无需关心）：`--silent --dir= --desktop-dir= --start-dir= --no-shortcuts --no-registry --no-launch --uninstall`

![安装向导](screenshots/setup-1-intro.png)

![安装完成](screenshots/setup-2-done.png)

![卸载确认](screenshots/setup-3-uninstall.png)

## 命令行版（RD-EverSearch-CLI-1.0.0-win64.zip）

解压到任意文件夹，直接双击或终端运行 `RD-EverSearch-CLI.exe`：

```text
RD-EverSearch-CLI.exe                        进入交互搜索模式
RD-EverSearch-CLI.exe <关键词...>            一次性搜索，每行输出一个完整路径，可管道
RD-EverSearch-CLI.exe find [选项] <关键词...> 同上
RD-EverSearch-CLI.exe index [选项]           重建索引并更新缓存
RD-EverSearch-CLI.exe --help / -V
```

交互模式：输入关键词回车搜索；输入结果编号在资源管理器定位；`:limit N` 改显示上限；
`:r` 重建索引；`:i` 查看各盘索引信息；`:h` 帮助；`:q` 退出。

### 查询语法（GUI / CLI 通用）

| 写法 | 含义 | 示例 |
| --- | --- | --- |
| `词1 词2` | 空格分隔 = 同时满足（AND） | `report 2026` |
| `*` `?` | 通配符（不区分大小写） | `*.rs`、`setup?.exe` |
| `ext:rs` / `ext:rs,exe` | 按扩展名过滤（多个为「或」） | `ext:docx,pdf` |
| `is:dir` / `is:file` | 只看目录 / 只看文件 | `node_modules is:dir` |
| `path:xxx` 或含 `\` 的词 | 在完整路径中匹配 | `path:\src\main`、`Users\g3810` |
| `-xxx` / `-ext:tmp` | 排除 | `*.log -old`、`-ext:tmp` |

### 选项

| 选项 | 说明 |
| --- | --- |
| `--fresh`, `-f` | 忽略缓存强制重扫 |
| `--no-cache` | 不读缓存（仍会写缓存） |
| `--drives C,D` / `-d C,D` | 只索引指定盘符（对 GUI 同样有效：`RD-EverSearch.exe --drives E,F`） |
| `--limit N`, `-n N` | 限制输出条数（一次性搜索默认 100） |
| `--all`, `-a` | 一次性搜索输出全部命中 |

## 图形界面版功能（RD-EverSearch.exe）

直接双击 `RD-EverSearch.exe`，或在终端输入 `RD-EverSearch.exe` 回车：会弹出窗口并自动置前，不占用终端。

```text
┌ RD-EverSearch — 轻量文件搜索 ────────────────────────────────────────┐
│  🔍  *.pdf                                            [ F5 重建 ]  │  ← 白色圆角搜索卡片，焦点朱红描边
│  ┌───────────┐ ┌───────────┐ ┌───────────┐ ┌───────────┐          │
│  │ C:  63 项 │ │ D: 15 项  │ │ E: 24 项  │ │ F:  2 项  │  …       │  ← 每盘一张白色圆角卡片，当前列朱红描边
│  │ 文件名 目录│ │ 文件名 目录│ │ 文件名 目录│ │ ██ 选中行 │          │  ← 选中行墨色圆角胶囊反白
│  └───────────┘ └───────────┘ └───────────┘ └───────────┘          │
│ ● 106 项 · 44.6 ms · 5 个盘        [↑↓]选择 [←→]换列 [Enter]打开 … │
└────────────────────────────────────────────────────────────────────┘
```

- **按盘分列卡片**：有几个盘就有几张独立白色圆角卡片（固定盘和 U 盘/移动盘都会列出），按盘分列展示；
  卡片头部是圆角盘符徽标 + 灰色卷标 + 右对齐的 `命中数 项` 胶囊；当前列用朱红徽标 + 朱红描边标出
- **每行两层信息**：文件名用墨色粗体、从列左侧对齐起笔；所在目录跟在后面用灰色正文。
  名字超长时只截断文件名；目录太长时缩成 `…\最后几级\`；放不下就只留文件名，不会把名字挤没
- **选中与悬停**：选中行是墨色圆角胶囊反白字，悬停行是浅灰圆角胶囊
- **实时搜索**：每敲一个字/删一个字就立即重新搜索，底部状态栏显示总命中数与耗时
- **操作**：`↑ ↓ ← →` 选择结果 / 切换盘列，`Enter` 或双击用默认程序打开，`Esc` 清空，`F5` 重建索引；点击结果后焦点自动回到搜索框
- **后台建索引**：索引在线程里建立，界面不卡；每就绪一个盘就立刻可搜
- **现代首页**：启动时居中显示放大镜徽标 + “输入文件名，立即搜索”；下面三枚示例查询胶囊（`*.pdf`、`ext:png is:dir`、`-ext:tmp`）可以直接点击搜索；再下面是一排各盘状态胶囊（绿色点 = 已就绪，朱红点 = 索引中）
- **无结果 / 建索引中**：同一欢迎区显示对应文案和各盘状态；底部状态栏同步给出进度
- 可指定只索引哪些盘：`RD-EverSearch.exe --drives E,F`

### 界面设计（现代卡片式，冷灰 + 白卡 + 朱红 + 翠绿状态点）

按 `design-taste-frontend` / Taste Skill 2.6 的“克制的工具界面”方向重做：去掉纸面感，改为
悬浮圆角搜索卡片 + 按盘独立的白色圆角卡片 + 胶囊式标签/键帽提示，层级更轻、更现代。

| 项 | 做法 |
| --- | --- |
| 底色 / 文字 | 冷灰画布 `#F2F3F5` + 纯白卡片 `#FFFFFF`，墨色 `#111827`，中性灰 `#6B7280` 做次级信息，细线 `#E5E7EB` |
| 强调色 | 朱红 `#DE492B`：搜索焦点描边、当前列徽标与卡片描边、示例胶囊悬停；翠绿 `#16A36A` 仅用于「索引就绪」状态点 |
| 字体 | `Segoe UI Variable Display` + `Segoe UI Variable Text`，中文由 GDI 自动回退微软雅黑 |
| 层级 | 标题 26px 粗体；文件名 15px 粗体；目录 14px 常规灰；计数/卷标 13px 胶囊；快捷键 12px 键帽 |
| 选中 | 墨色圆角胶囊反白（文件名纯白、目录浅灰），当前列朱红描边 + 朱红盘符徽标 + 墨色选中行 |
| 搜索框 | 白色圆角卡片内嵌原生 EDIT（输入法可用），左侧放大镜图标，右侧 `F5 重建` 胶囊；聚焦 2px 朱红描边 |
| 首页 | 浅朱红圆形放大镜徽标、标题、说明、三枚可点击示例胶囊、各盘状态胶囊（绿点/朱红点/灰点） |
| 缩放 | `SetProcessDPIAware` + 按系统 DPI 缩放所有尺寸/字体/圆角（本机 150%） |
| 滚动条 | 首页自动隐藏，结果页才出现，避免空白页右侧留一条灰轨 |

![启动首页：空状态提示](screenshot-home.png)

## 两种索引模式（速度来源）

| 模式 | 触发条件 | 原理 | 实测 |
| --- | --- | --- | --- |
| MFT（最快） | 以管理员身份运行 + NTFS 分区 | `FSCTL_ENUM_USN_DATA` 线性枚举 MFT 记录 | 预计 1–3 秒/盘（见下方说明） |
| 目录遍历（回退） | 普通权限 / exFAT 等非 NTFS | `FindFirstFileExW(FindExInfoBasic + LARGE_FETCH)` + 顶层目录多线程并行 | E: 150,253 项 **10.6 秒**；F: 44,029 项 4.7 秒 |
| 缓存加载 | `%LOCALAPPDATA%\RD-EverSearch\<盘>.idx` 存在 | 直接读二进制缓存 | 9 毫秒/盘 |

搜索耗时（纯内存扫描）：

| 查询 | 索引规模 | 耗时 |
| --- | --- | --- |
| `Cargo.toml` | E: 150,253 项 | 5.2 ms |
| `*.dll`（命中 188 项） | E: + F: 共 194,282 项 | 10.0 ms |
| `报告`（中文，命中 44 项） | E: + F: 共 194,282 项 | 20.9 ms |
| `*.pdf`（命中 106 项，5 盘分列） | C+D+E+F+G 共 910,708 项 | 44.1 ms |
| `screenshot`（zip 解压出的 `RD-EverSearch-CLI.exe`，缓存命中） | 本机 5 个盘缓存 | 29.0 ms |

> 关于 MFT 模式：开发会话没有管理员权限，**MFT 路径没有做真机运行验证**；其难点（USN_RECORD_V2
> 二进制解析、48 位 FRN 掩码、父目录回溯拼路径）由单元测试覆盖。想启用：在“以管理员身份运行”的终端里
> 执行 `RD-EverSearch-CLI.exe index` 或在窗口里按 `F5`。

## 为什么又快又小

- **省内存的扁平索引**：每个条目只存「文件名 + 父节点下标(u32) + 标志位(u8)」，不预存完整路径；
  路径只在显示时沿父指针回溯拼接。15 万项索引只占约 8 MB，进程内存约 19–21 MB
- **匹配走无分配快路径**：ASCII 子串/通配符直接在字节上折叠大小写比较；中文等非 ASCII 才退回小写化比较
- **目录遍历做了两处提速**：`FindExInfoBasic` 不取 8.3 短名 + `LARGE_FETCH` 大缓冲；顶层目录线程池并行
- **索引缓存**：建好的索引写入 `%LOCALAPPDATA%\RD-EverSearch\<盘>.idx`，下次启动 9 毫秒加载
- **界面零依赖**：直接 FFI 调 Win32/GDI 自绘（双缓冲防闪烁），安装程序同样是零依赖 Win32/GDI

## 源码结构（RD-EverSearch 1.0.0）

```text
RD-EverSearch/               ← 仓库根（本地目录名 ers-1.0）
├─ Cargo.toml                package = "rd-eversearch"；version 1.0.0；零第三方依赖；features default=["gui","cli"]
├─ src/
│  ├─ lib.rs                 库入口（crate 名 rd_eversearch）：#[cfg(feature="cli")] pub mod cli；#[cfg(feature="gui")] pub mod gui
│  ├─ bin/rd-eversearch.rs   GUI 入口 → 编译产物复制为 RD-EverSearch.exe（仅 gui feature，windows 子系统）
│  ├─ bin/rd-eversearch-cli.rs CLI 入口 → 编译产物复制为 RD-EverSearch-CLI.exe（仅 cli feature，控制台子系统）
│  ├─ gui.rs                 纯 Win32 界面（窗口类 RDEverSearchMainWindowClass，标题 RD-EverSearch — 轻量文件搜索）
│  ├─ cli.rs                 命令行解析与交互循环（只调 build::*，不含 GUI 文案）
│  ├─ build.rs               两版共用：BuildOpts / parse_drives / build_one（ANSI 静默输出）
│  ├─ sys.rs                 最小 FFI + 盘符枚举（控制台相关 FFI 仅 cli feature）
│  ├─ mft.rs / walk.rs       索引来源：MFT 枚举 / 目录遍历回退
│  ├─ index.rs / query.rs    扁平索引、查询解析与匹配
│  └─ cache.rs               二进制索引缓存读写（%LOCALAPPDATA%\RD-EverSearch）
├─ installer/                独立安装程序 crate（package = "rd-eversearch-setup"，零依赖）
│  ├─ src/main.rs            安装/卸载向导、快捷方式、注册表、自删批处理
│  ├─ staging/RD-EverSearch.exe  内嵌用的 GUI-only 副本
│  └─ target/release/rd-eversearch-setup.exe
├─ staging/cli/RD-EverSearch-CLI.exe  单独编译的 CLI-only 产物
├─ staging/gui/RD-EverSearch.exe      单独编译的 GUI-only 产物
├─ packaging/RD-EverSearch-CLI-1.0.0/ zip 打包源（RD-EverSearch-CLI.exe + 使用说明.txt）
├─ scripts/build-dist.ps1    一键重建两版二进制 + 安装程序 + dist 压缩包
├─ screenshots/              安装向导 / 完成 / 卸载确认 / 已卸载 实测截图
├─ dist/                     最终发行物（RD-EverSearch-Setup-1.0.0.exe、RD-EverSearch-CLI-1.0.0-win64.zip、SHA256SUMS.txt）
├─ LICENSE                   MIT + No Capture License（MITNC-1.1，Copyright (c) 2026 maple）
├─ ANTI-CLAUDE.md            反克劳德声明（中英双语）
├─ CHANGELOG.md              版本更新日志
├─ CONTRIBUTING.md           贡献指南（含不接受 Claude 贡献条款）
├─ SECURITY.md               安全策略与漏洞报告方式
├─ .gitignore / .gitattributes
└─ screenshot-gui.png / screenshot-home.png   主界面截图
```

## 测试与验收记录（1.0.0）

- CLI 单独编译：`RD-EverSearch-CLI.exe -V` → `RD-EverSearch 1.0.0`；zip 解压后一次性查询 `screenshot` 命中 589 项、33.0 ms
- 安装程序静默全链路（含空格路径 `test-run\final\my apps\RD-EverSearch tool`）：写入 `RD-EverSearch.exe` 450,048 B + `uninstall.exe` 742,400 B；桌面/开始菜单 `RD-EverSearch.lnk` 1354 B，Target 指向安装目录；HKCU `Uninstall\RD-EverSearch` 存在；卸载后安装目录、两个快捷方式、注册表项全部清除
- 现代 UI 实测（2026-12-28，150% DPI，窗口 1800×1140 物理像素）：首页欢迎区、`*.pdf` 五盘卡片结果页均已重拍；用鼠标消息点击示例胶囊 `*.pdf` 成功切换到结果页（106 项 · 约 44 ms · 5 个盘）；`cargo test --release` 通过；`build-dist.ps1` 一键重建通过；安装向导色板更新后启动与静默安装/卸载复测通过
- 安装向导 GUI 流程（150% DPI，900×630 客户区）：点击「安装」→「安装完成」→ 退出；运行安装目录的 `uninstall.exe` → 确认「卸载」→「已卸载」→ 关闭后目录与快捷方式清空
- 二进制隔离：见上方「两版严格隔离」表格

## 重新编译与打包

- Rust 1.101.0（`x86_64-pc-windows-gnu`），装在 `E:\Agent\Rust`
- 一键打包（重建 GUI-only / CLI-only / 安装程序 / dist）：

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

- 单独跑测试：`cargo test --release`

## 开源许可与仓库文档

本项目采用的是 **MIT + No Capture License（MITNC-1.1，SPDX：`LicenseRef-MITNC-1.1`）**，不是标准 MIT：在 MIT 风格授权的基础上，明确把 Anthropic PBC 及其关联方、代表其行事的人员，以及 Claude、Claude Code、ClaudeBot 等产品、爬虫、自动化代理与内部研究模型排除在授权范围之外，并保留全部文本与数据挖掘权利。它属于 **source-available**（非 OSI 认证开源），GitHub 会显示为 `Other` / 自定义许可，这是反克劳德条款带来的必然结果。

| 文档 | 作用 |
| --- | --- |
| [`README.md`](README.md) | 项目介绍、下载、用法、编译与打包 |
| [`LICENSE`](LICENSE) | MITNC-1.1 许可全文（`installer/LICENSE` 保留同一份副本） |
| [`ANTI-CLAUDE.md`](ANTI-CLAUDE.md) | **反克劳德声明**（中英双语：开发工具声明、拒绝 Claude 贡献、拒绝抓取训练、衍生作品义务） |
| [`CHANGELOG.md`](CHANGELOG.md) | 版本更新记录（1.0.0 / 0.3.0 基线） |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | 贡献指南与提交前检查 |
| [`SECURITY.md`](SECURITY.md) | 安全策略与漏洞报告方式 |
| [`.gitignore`](.gitignore) / [`.gitattributes`](.gitattributes) | 忽略 `target/` 等构建产物，固定换行与二进制属性 |

推送到 GitHub / Gitee 后建议：仓库名填 `RD-EverSearch`；仓库简介填 `RD-EverSearch：Rust × 豆包打造的轻量文件搜索，纯 Win32 GUI + CLI 双发行版，按盘分列、毫秒级检索`；主题（Topics）填 `rust`、`file-search`、`everything`、`windows`、`win32`、`cli`、`doubao`；Gitee 开源需要完成实名认证。

## 已知限制 / 后续可做

- 索引是一次性快照，不监听 USN Journal 做实时增量（改动文件后按 `F5` / `:r` 重建）
- 普通权限首次运行要扫一遍盘（C/D/E 在 NVMe 上，G 是 USB 移动硬盘会慢一些）；之后走缓存秒开
- 非 NTFS 分区（如本机 exFAT 的 F:）只能走目录遍历
- 不支持正则、文件内容全文搜索、大小/时间过滤；高 DPI 已按系统缩放做适配（不支持跨显示器动态切换 DPI）
- 安装程序未做代码签名（首次运行可能出现 SmartScreen 提示），也未包含自动更新