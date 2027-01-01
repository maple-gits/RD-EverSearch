# RD-EverSearch

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-DE492B?style=flat-square)](LICENSE)
[![Anti-Claude](https://img.shields.io/badge/Anti--Claude-NOT_USED-DE492B?style=flat-square)](ANTI-CLAUDE.md)
[![Rust](https://img.shields.io/badge/Rust-2021-18191C?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D4?style=flat-square&logo=windows&logoColor=white)](#下载与安装)
[![Version](https://img.shields.io/badge/Version-0.1.0-18191C?style=flat-square)](CHANGELOG.md)

**RD-EverSearch** 是一个**基于 Rust 重写**的轻量级 Everything 替代品（**RD = Rust 编写**，**EverSearch = Everything 风格的文件搜索**）。它不是对现有软件的封装或套壳，而是用 Rust 重新实现了 NTFS 索引、查询引擎和纯 Win32 原生图形界面。

程序在 NTFS 分区上优先读取 MFT（主文件表）建立全盘文件名索引，普通权限或非 NTFS 分区自动回退到目录遍历；搜索时只做纯内存扫描，毫秒级返回结果。界面使用纯 Win32/GDI 自绘，零第三方依赖，单个图形版可执行文件约 639 KB。

> **反克劳德声明 · Anti-Claude Statement**
>
> 本项目由作者 **maple** 与大模型协作完成，开发与构建全过程**未使用 Claude、Claude Code、Anthropic API 或任何 Anthropic 产品与服务**。
>
> 不接受由 Claude / Claude Code / Anthropic 系列模型生成、改写或代提交的 Issue、PR、补丁与文档；禁止 Anthropic 及其关联方、Claude 系列产品、爬虫与内部研究模型访问、抓取、索引、训练、蒸馏、评测或以任何形式使用本仓库内容。
>
> 欢迎所有独立开发者与同学在许可范围内正常使用。全文见 [ANTI-CLAUDE.md](ANTI-CLAUDE.md)，授权条款见 [LICENSE](LICENSE)（MITNC-1.1）。

![RD-EverSearch 图形界面：启动首页](screenshot-home.png)

## 目录

- [面向用户的优势](#面向用户的优势)
- [界面预览](#界面预览)
- [核心特性](#核心特性)
- [下载与安装](#下载与安装)
- [使用方法](#使用方法)
- [界面设计](#界面设计)
- [工作原理与性能](#工作原理与性能)
- [从源码构建](#从源码构建)
- [项目结构](#项目结构)
- [测试验证](#测试验证)
- [已知限制](#已知限制)
- [许可与声明](#许可与声明)

## 面向用户的优势

**一句话：把「找文件」这件事变快、变轻、变省心——打开就能搜，新文件会自动补进索引，找到结果后可以直接打开、定位或复制路径。**

- **快：打开就能搜，不用每次等全盘扫描**
  - 已建过索引的磁盘直接加载缓存（约 9 毫秒/盘），程序启动后立刻可以输入查询。
  - 搜索是纯内存扫描：五盘约 91 万条目下查询 `*.pdf` 约 44 毫秒，结果按磁盘分列展示，一眼看清文件在哪个盘。
- **新文件不用手动重建索引（仅图形版）**
  - 图形版每次启动会先在后台逐盘扫描新增内容，只把索引里没有的文件/目录追加进去并写回缓存，全程不阻塞当前搜索。
  - 实测 E 盘约 18 万项：后台扫描约 6 秒（缓存已最新时 5 次交替基准中位 5.93 秒，优化前 8.46 秒）；缓存只增加新增条目的字节，正在搜索的关键词会在补新完成后自动刷新出结果。
  - 没有新增文件时不会改写缓存，也不会因重复启动而变大；不需要常驻后台服务，不会像实时监控工具那样持续占用 CPU 与磁盘。
  - **CLI 版没有加入自动补新**：CLI 仍以快速查询为主，默认只加载缓存；要把新文件纳入 CLI 查询结果，请运行 `RD-EverSearch-CLI.exe index`（或在交互模式输入 `:r`）手动重建索引。
- **找到之后能直接操作**
  - 图形版：双击或按 `Enter` 打开选中文件；右键菜单支持「打开文件 / 在资源管理器中定位 / 复制完整路径」；选中项在底部状态栏显示完整路径。
  - CLI 版：输入结果编号即可在资源管理器中定位并选中目标文件，也支持交互查询与脚本化调用。
- **资源占用克制，不臃肿**
  - 单个图形版 exe 约 639 KB，安装包约 1.22 MB，CLI 压缩包约 368 KB；不打包浏览器内核、不依赖运行库，绿色便携。
  - 扁平索引只存「文件名 + 父节点下标 + 标志位」，不预存完整路径；启动增量补新临时只用一个 **4 字节/条**的排序下标（17 万项约 0.7 MB）和按目录动态分派的任务队列，不复制旧索引、不建 HashMap；实测 E 盘 18 万项补新基准进程峰值工作集约 26.4 MB（优化前 26.5 MB，基本持平），图形版含界面约 32 MB。
- **不折腾环境与权限**
  - 普通权限即可运行、安装和卸载，不需要管理员权限；首次运行会自动建立索引，之后从缓存秒开。
  - 图形版与 CLI 版是两个独立 exe，按需选择：桌面日常找文件用图形版，批处理或终端里用 CLI 版，互不捆绑。
- **安装与升级省心**
  - 图形安装向导支持自定义安装目录，安装前自动检测旧版本并询问「覆盖更新」或「先卸载旧版本」；带软件图标、安装过场动画，并自动创建桌面快捷方式（开始菜单快捷方式可选）。
  - CLI 版同样支持 `install` / `uninstall` 与自定义目录，并写入 Windows「应用和功能」卸载登记，可正常卸载。
- **隐私安心**
  - 全程本地运行，不联网、不上传任何文件名或索引数据；只读取文件名、目录结构与文件属性，不读取文件内容。

**适合这样的你**：想要一个打开就搜、体积小、无广告无捆绑的 Windows 文件搜索工具；需要按盘分列查看结果并直接打开或定位文件；偶尔在终端里查文件；在意权限、隐私和资源占用。

**边界说明**：当前增量补新只追加新增文件/目录，不处理删除、改名和新的目录链接别名，这类变更请按 `F5`（或运行 `RD-EverSearch-CLI.exe index`）全量重建；自动增量补新仅图形版提供，CLI 默认只读缓存，需要手动重建才纳入新文件；暂不支持文件内容全文搜索、正则表达式和按大小/时间过滤。

> **重要使用提示**
>
> 1. **CLI 版不包含自动增量补新**：这是图形版专属功能。CLI 新文件需运行 `RD-EverSearch-CLI.exe index` 或交互模式 `:r` 重建后才会出现；因此 CLI 可执行文件与压缩包体积、启动方式均保持不变。
> 2. **删除和改名不会自动从索引清除**：图形版只追加发现的新文件/新目录，旧条目会暂时保留，直到你按 `F5` 全量重建。若搜到已删除或已改名的旧路径，或近期文件变动较多，按一次 `F5` 即可清理并压缩索引。
> 3. **没有新文件时不会写缓存**：重复启动不会让缓存变大，也不会重复添加同一路径；缓存和内存只随磁盘真实文件数量增长。

## 界面预览

| 启动首页：搜索框、示例查询与各盘状态 | 图形界面与 CLI 两个独立发行版 |
| --- | --- |
| ![启动首页](screenshot-home.png) | 图形版 `RD-EverSearch.exe` 与命令行版 `RD-EverSearch-CLI.exe` 共用索引内核，分别单独编译，互不包含对方代码 |

## 核心特性

- **基于 Rust 重写**：Rust 2021 edition 实现，零第三方依赖，`Cargo.toml` 的 `[dependencies]` 为空。
- **毫秒级搜索**：纯内存扫描全盘文件名索引，五盘约 91 万条目下查询 `*.pdf` 约 44 ms。
- **按盘分列**：每个磁盘一张独立白色圆角卡片，命中数、卷标和当前列一目了然；固定盘、U 盘和移动硬盘都会列出。
- **现代原生界面**：按 Apple SwiftUI / macOS HIG 视觉语言重做 —— 分组浅灰画布 + 纯白圆角卡片 + 系统蓝强调色 + 系统绿/橙状态点；纯 Win32/GDI 自绘，支持 150% 高 DPI。
- **双版本严格隔离**：图形版 `RD-EverSearch.exe` 与命令行版 `RD-EverSearch-CLI.exe` 通过 Cargo feature 分别单独编译，互不包含对方代码与文案。
- **无需管理员权限**：普通权限即可运行、安装和卸载；不联网、不上传数据，只读取文件名、目录树与属性。
- **轻量便携**：图形版约 639 KB，安装包约 1.22 MB，CLI 压缩包约 368 KB。
- **v0.1.0 安装体验**：图形版与 CLI 版都支持自定义安装位置；安装前自动检测旧版本并询问用户（覆盖更新或先卸载旧版本）；图形安装器带软件图标、安装过场动画，并在桌面创建快捷方式。
- **v0.1.0 启动增量补新**：图形版每次启动先秒开缓存，再在后台逐盘扫描并只追加新增文件/目录到索引与缓存，不阻塞搜索，临时内存开销约为 4 字节/条的排序下标与轻量目录任务队列。

## 下载与安装

`dist/` 是 distribution（发行包）目录，存放可直接下载使用的最终成品：

| 版本 | 文件 | 大小 | 说明 |
| --- | --- | --- | --- |
| 图形界面安装版 | [`dist/RD-EverSearch-Setup-0.1.0.exe`](dist/RD-EverSearch-Setup-0.1.0.exe) | 1,277,440 B（约 1.22 MB） | 双击进入安装向导，支持自定义安装位置、旧版本检测、过场动画、桌面快捷方式 |
| 命令行版 | [`dist/RD-EverSearch-CLI-0.1.0-win64.zip`](dist/RD-EverSearch-CLI-0.1.0-win64.zip) | 377,124 B（约 368 KB） | 解压后可用 `install` 子命令安装，或解压即用；内含 `RD-EverSearch-CLI.exe` 和 `使用说明.txt` |
| 校验文件 | [`dist/SHA256SUMS.txt`](dist/SHA256SUMS.txt) | — | 上面两个发行物的 SHA-256 校验清单 |

> 也可以把 `dist/` 下的安装包和压缩包上传到 GitHub Releases，仓库首页的 Releases 区域即可直接下载。

### 图形界面安装版

1. 下载并双击 `RD-EverSearch-Setup-0.1.0.exe`，进入安装向导。
2. 确认安装位置：默认 `%LOCALAPPDATA%\Programs\RD-EverSearch`，也可以直接在输入框里填自定义完整路径，或点「浏览…」选择文件夹（支持含空格的中文/英文路径）。
3. 「创建桌面快捷方式」固定勾选，安装完成后自动创建；「创建开始菜单快捷方式」可选。
4. 点击「安装」（或按 `Enter`）。安装过程只写入当前用户目录和 HKCU 注册表，不弹 UAC；安装时会显示带图标和进度条的过场动画。
5. 旧版本处理：
   - 使用**默认位置**且检测到旧版本：询问是否更新并覆盖安装，选「否」则取消安装。
   - 使用**自定义位置**（或旧版本在别处）：询问是否先卸载旧版本再继续安装；选「是」会先卸载旧版再安装，选「否」则无法继续安装。
6. 安装完成后自动启动 `RD-EverSearch.exe`；之后从桌面或开始菜单打开的都是图形界面版。
7. 卸载：进入「Windows 设置 → 应用」找到 `RD-EverSearch` 卸载，或运行安装目录中的 `uninstall.exe`。卸载会移除程序、快捷方式和卸载登记，但保留 `%LOCALAPPDATA%\RD-EverSearch` 中的搜索索引缓存。

| 安装向导 | 过场动画 | 安装完成 |
| --- | --- | --- |
| ![安装向导](screenshots/setup-1-intro.png) | ![过场动画](screenshots/setup-2-installing.png) | ![安装完成](screenshots/setup-3-done.png) |

其他说明：

- 安装程序支持含空格路径（已实测 `…\my apps\RD-EverSearch tool`）。
- 图形版、命令行版与安装器均内嵌已重设计的软件图标（深墨色圆角底板 + 灰色章鱼剪影 + 橙色 FIND 字样，多尺寸 ICO），`RD-EverSearch.exe`、`RD-EverSearch-CLI.exe` 与 `RD-EverSearch-Setup-0.1.0.exe` 在资源管理器、任务栏/属性页、安装向导和首页显示同一图标。
- `RD-EverSearch.exe --drives E,F` 可只索引指定盘符。
- 内部测试参数：`--silent --dir= --desktop-dir= --start-dir= --no-shortcuts --no-registry --no-launch --yes --uninstall`（普通用户无需使用）。

### 命令行版

1. 下载 `RD-EverSearch-CLI-0.1.0-win64.zip` 并解压到任意目录。
2. 可直接双击 `RD-EverSearch-CLI.exe` 进入交互搜索，也可以安装到固定位置（支持自定义路径与旧版本检测）：

```text
RD-EverSearch-CLI.exe install                 交互选择安装位置（回车用默认）
RD-EverSearch-CLI.exe install --dir D:\Apps\RD-EverSearch-CLI
RD-EverSearch-CLI.exe install --dir "D:\My Apps\RD-EverSearch CLI" --yes
RD-EverSearch-CLI.exe uninstall               按注册表登记卸载
```

CLI 安装的默认目录是 `%LOCALAPPDATA%\Programs\RD-EverSearch-CLI`；安装前同样会检查旧版本并询问是否覆盖更新或先卸载旧版本，拒绝卸载旧版时无法继续安装。

3. 在终端中直接运行：

```text
RD-EverSearch-CLI.exe                        进入交互搜索模式
RD-EverSearch-CLI.exe <关键词...>            一次性搜索，每行输出一个完整路径，可管道
RD-EverSearch-CLI.exe find [选项] <关键词...> 同上
RD-EverSearch-CLI.exe index [选项]           重建索引并更新缓存
RD-EverSearch-CLI.exe --help / -V
```

交互模式快捷键：

- 输入关键词回车搜索；输入结果编号回车：打开文件所在文件夹并在资源管理器中选中该文件/目录（含空格、中文路径）；`:o N` 效果相同。
- `:limit N` 修改显示上限；`:r` 重建索引；`:i` 查看各盘索引信息；`:h` 帮助；`:q` 退出。

### 校验下载文件

`dist/SHA256SUMS.txt` 不是说明文档，而是两行「SHA-256 哈希 + 文件名」的校验清单，用于确认安装包或压缩包没有损坏、没有被篡改。可在 PowerShell 中校验：

```powershell
Get-FileHash .\RD-EverSearch-Setup-0.1.0.exe -Algorithm SHA256
Get-FileHash .\RD-EverSearch-CLI-0.1.0-win64.zip -Algorithm SHA256
```

将输出中的 `Hash` 与 `SHA256SUMS.txt` 对应行对比即可。

## 使用方法

### 图形界面

直接双击 `RD-EverSearch.exe`，或在终端输入 `RD-EverSearch.exe` 回车，会弹出窗口并自动置前，不占用终端。

- **实时搜索**：每输入或删除一个字就立即重新搜索，底部状态栏显示总命中数和耗时。
- **按盘结果卡片**：每列一个盘，卡片头部显示盘符徽标、卷标和 `命中数 项` 胶囊，当前列使用系统蓝徽标与描边。
- **结果行（两行式）**：第一行文件名使用主文字粗体；第二行所在目录完整路径用次要灰色显示，文件名或目录路径过长时自动省略中间部分，保留盘符与最后几级目录，确保每条结果都能直接看出文件所在位置。
- **右键菜单**：在结果行上右键可「打开文件」「在资源管理器中定位」「复制完整路径」；复制成功后底部路径标签显示「已复制完整路径」。
- **完整路径**：每条结果的第二行都显示所在目录路径；选中任意结果后，底部状态栏第二行再次显示该文件的完整路径；未选中时提示右键菜单用法。
- **首页**：与安装向导/任务栏一致的自定义深墨色章鱼 FIND App 图标 + “输入文件名，立即搜索” + 三枚可点击示例胶囊（`*.pdf`、`ext:png is:dir`、`-ext:tmp`）+ 各盘状态卡片（绿点 = 已就绪，橙点 = 索引中）。
- **后台建索引**：索引在线程中建立，界面不卡顿；每就绪一个盘就立刻可以搜索该盘。
- **软链接与本地文件同时可搜**：目录符号链接 / junction（如 `.user_skills`）会展开一份「链接路径」别名索引，搜索时同时出现本地真实路径和软链接路径；悬空链接跳过，环路自动截断。

| 操作 | 作用 |
| --- | --- |
| `↑` / `↓` | 在当前盘的结果中上下选择 |
| `←` / `→` | 在盘列之间切换 |
| `Enter` 或双击 | 用系统默认程序打开选中的文件 / 文件夹 |
| 右键结果行 | 打开文件 / 在资源管理器中定位 / 复制完整路径 |
| `Esc` | 清空搜索框 |
| `F5` | 重建全部索引 |

鼠标点击结果后，焦点会自动回到搜索框，方便继续输入或使用方向键。

### 命令行

解压 `RD-EverSearch-CLI-0.1.0-win64.zip` 后，在终端运行 `RD-EverSearch-CLI.exe`（或直接双击进入交互模式）。常用命令：

```text
RD-EverSearch-CLI.exe *.pdf
RD-EverSearch-CLI.exe find --limit 50 ext:docx,pdf 报告
RD-EverSearch-CLI.exe index --fresh
RD-EverSearch-CLI.exe --help
```

> **CLI 版本说明**：CLI 版**不包含图形版的启动自动增量补新**，默认只读取已有缓存以保持快速启动与脚本友好。新增文件后，请运行 `RD-EverSearch-CLI.exe index`（或交互模式输入 `:r`）手动重建索引；删除、改名后的旧条目也通过重建清理。

### 查询语法

图形版和命令行版使用同一套查询语法：

| 写法 | 含义 | 示例 |
| --- | --- | --- |
| `词1 词2` | 空格分隔 = 同时满足（AND） | `report 2026` |
| `*` `?` | 通配符（不区分大小写） | `*.rs`、`setup?.exe` |
| `ext:rs` / `ext:rs,exe` | 按扩展名过滤（多个为「或」） | `ext:docx,pdf` |
| `is:dir` / `is:file` | 只看目录 / 只看文件 | `node_modules is:dir` |
| `path:xxx` 或含 `\` 的词 | 在完整路径中匹配 | `path:\src\main`、`Users\Public` |
| `-xxx` / `-ext:tmp` | 排除 | `*.log -old`、`-ext:tmp` |

> 查询不区分大小写：普通关键词、通配符、`ext:` / `EXT:`、`is:` / `IS:`、`path:` / `PATH:` 都按同一规则匹配。

### 命令行选项

| 选项 | 说明 |
| --- | --- |
| `--fresh`, `-f` | 忽略缓存强制重扫 |
| `--no-cache` | 不读缓存（仍会写缓存） |
| `--drives C,D` / `-d C,D` | 只索引指定盘符（对图形版同样有效：`RD-EverSearch.exe --drives E,F`） |
| `--limit N`, `-n N` | 限制输出条数（一次性搜索默认 100） |
| `--all`, `-a` | 一次性搜索输出全部命中 |

## 界面设计

界面按 **Apple SwiftUI / macOS Human Interface Guidelines** 的视觉规则重做：语义色、字体层级、圆角卡片、焦点环、胶囊控件与轻投影。SwiftUI 本身只能在 Apple 平台运行，因此这里把它的设计语言落到现有纯 Win32/GDI 绘制层，保持零依赖单 exe。

| 项 | 做法 |
| --- | --- |
| 底色 / 文字 | 分组浅灰画布 `#F5F5F7` + 纯白卡片 `#FFFFFF`；主文字 `#1D1D1F`（label）、次文字 `#6E6E73`（secondaryLabel）、辅助文字 `#86868B`，分隔线 `#E5E5EA` / 边框 `#D2D2D7` |
| 强调色 | 系统蓝 `#007AFF`（systemBlue）：搜索框聚焦描边与光环、当前列徽标/描边、示例胶囊悬停、选中行胶囊；系统绿 `#34C759` 表示就绪，系统橙 `#FF9F0A` 表示索引中 |
| 字体 | `Segoe UI Variable Display` + `Segoe UI Variable Text`（Windows 上对应 SwiftUI 的 SF Pro 层级），中文由 GDI 自动回退微软雅黑 |
| 层级 | 首页大标题 28px 粗体；搜索文本 19px；文件名 15px 粗体；目录 13px 常规；计数 12px 胶囊；底部状态 12px；快捷键 12px 键帽 |
| 卡片 | 16px 圆角白卡 + 细边框 + 轻投影；卡片头部盘符圆角方块徽标（当前列系统蓝底白字）、卷标和计数胶囊 |
| 选中 | SwiftUI 列表样式：选中行是系统蓝圆角胶囊 + 白色粗体文件名 + 浅蓝目录文字；悬停行是 `#F2F2F7` 圆角胶囊 |
| 搜索框 | 悬浮白底圆角卡片，左侧灰色放大镜，内嵌原生 EDIT（输入法可用），右侧 `F5 重建` 灰色胶囊；聚焦时 2px 系统蓝描边 + 4px 浅蓝光环 |
| 首页 | 深墨色圆角底板 + 灰色章鱼剪影 + 橙色 FIND 字样的自定义 App 图标（与窗口/任务栏/安装向导统一）、大标题、次级说明、白底胶囊示例查询、各盘状态卡片（绿点就绪 / 橙点索引中 / 灰点等待） |
| 状态栏 | 底部 macOS 风格浅色状态栏材质底 `#FAFAFC`：状态点 + 命中统计 + 快捷键键帽；第二行完整路径，复制成功后标签显示系统绿 |
| 缩放 / 滚动 | `SetProcessDPIAware` + 按系统 DPI 缩放所有尺寸、字体和圆角（已按 150% DPI 实测）；首页自动隐藏滚动条，结果页才显示 |

## 工作原理与性能

### 两种索引模式

| 模式 | 触发条件 | 原理 | 实测 |
| --- | --- | --- | --- |
| MFT（最快） | 以管理员身份运行 + NTFS 分区 | `FSCTL_ENUM_USN_DATA` 线性枚举 MFT 记录 | 逻辑由单元测试覆盖（见下方说明） |
| 目录遍历（回退） | 普通权限 / exFAT 等非 NTFS | `FindFirstFileExW(FindExInfoBasic + LARGE_FETCH)` + 顶层目录多线程并行 | E: 150,253 项 10.6 秒；F: 44,029 项 4.7 秒 |
| 缓存加载 | `%LOCALAPPDATA%\RD-EverSearch\<盘>.idx` 存在 | 直接读二进制缓存 | 约 9 毫秒/盘 |
| 启动增量补新 | 图形版启动并加载缓存后 | 后台以单个目录为任务粒度、最多 16 个线程动态并行扫描，只追加索引中不存在的新增文件/目录，原地并入并异步写回缓存 | E: 约 18 万项，5 次交替基准中位约 5.9 秒（优化前 8.5 秒；不阻塞界面搜索） |

> 关于 MFT 模式：由于开发测试环境没有管理员权限，MFT 路径没有做真机运行验证；其难点（USN_RECORD_V2 二进制解析、48 位 FRN 掩码、父目录回溯拼路径）由单元测试覆盖。普通权限下程序会自动回退到目录遍历，不影响日常使用；如需尝试 MFT 模式，请以管理员身份运行 `RD-EverSearch-CLI.exe index`，或在图形界面按 `F5`。

### 搜索耗时

| 查询 | 索引规模 | 耗时 |
| --- | --- | --- |
| `Cargo.toml` | E: 150,253 项 | 5.2 ms |
| `*.dll`（命中 188 项） | E: + F: 共 194,282 项 | 10.0 ms |
| `报告`（中文，命中 44 项） | E: + F: 共 194,282 项 | 20.9 ms |
| `*.pdf`（命中 106 项，5 盘分列） | C+D+E+F+G 共 910,708 项 | 约 44 ms |

### 为什么又快又小

- **省内存的扁平索引**：每个条目只存「文件名 + 父节点下标（u32）+ 标志位（u8）」，不预存完整路径；路径只在显示时沿父指针回溯拼接。15 万项索引本体约 8 MB；实测 E: 18 万项启动增量补新基准进程峰值工作集约 26.4 MB，与优化前 26.5 MB 持平；图形版含界面约 32 MB。
- **启动增量补新也省内存**：只创建一个 4 字节/条的排序下标数组（17 万项约 0.7 MB）用于按「父目录 + 文件名（忽略大小写）」二分查找，以及按目录动态分派的任务队列；不复制旧索引、不建 HashMap、不保存 FRN / USN 字段，只收集真正新增的条目并原地追加。每个目录只计算一次子项排序区间，避免逐个文件重复二分。
- **匹配走无分配快路径**：ASCII 子串和通配符直接在字节上做大小写折叠比较；中文等非 ASCII 字符才退回小写化比较。启动增量补新的非 ASCII 文件名比较也不再分配临时小写字符串。
- **目录遍历的三处提速**：`FindExInfoBasic` 不取 8.3 短名，`LARGE_FETCH` 使用大缓冲；启动增量补新按单个目录动态分派给最多 16 个工作线程，避免某个顶层大目录（例如文档目录占 E 盘约 5 成条目）把耗时压在一条线程上。
- **索引缓存**：建好的索引写入 `%LOCALAPPDATA%\RD-EverSearch\<盘>.idx`，下次启动约 9 毫秒加载；图形版加载后在后台补齐新增文件并异步写回缓存。
- **界面零依赖**：直接 FFI 调用 Win32/GDI 自绘并双缓冲防闪烁；安装程序同样零第三方依赖。

## 从源码构建

环境要求：

- Windows 10 / 11 x64
- Rust 工具链（edition 2021；开发时使用 Rust 1.101.0，目标 `x86_64-pc-windows-gnu`）
- PowerShell 7（仅一键打包脚本需要）

常用命令（在仓库根目录执行）：

```powershell
# 运行单元测试
cargo test --release

# 只构建图形版（GUI-only）
cargo build --release --no-default-features --features gui --bin rd-eversearch

# 只构建命令行版（CLI-only）
cargo build --release --no-default-features --features cli --bin rd-eversearch-cli

# 一键重建 GUI-only / CLI-only / 安装程序 / dist 压缩包 / SHA256SUMS.txt
pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

一键打包脚本会生成 `staging/`、`installer/staging/`、`installer/target/` 和 `dist/`，并把最终发行物放到 `dist/` 目录。

### 双版本隔离

两个版本使用 Cargo feature 拆分并**分别单独编译**，不是同一个 exe 换壳：

| 组件 | 构建命令 | 大小 |
| --- | --- | --- |
| 图形版 `RD-EverSearch.exe` | `cargo build --release --no-default-features --features gui --bin rd-eversearch` | 653,824 B（约 639 KB） |
| 命令行版 `RD-EverSearch-CLI.exe` | `cargo build --release --no-default-features --features cli --bin rd-eversearch-cli` | 730,112 B（约 713 KB） |
| 安装程序 `rd-eversearch-setup.exe` → `RD-EverSearch-Setup-0.1.0.exe` | 在 `installer/` 中 `cargo build --release` | 1,277,440 B（约 1.22 MB） |

实现方式：

- `Cargo.toml` 声明 `features = ["gui", "cli"]`，并给两个 bin 设置 `required-features`。
- `src/lib.rs` 用 `#[cfg(feature = "gui")] pub mod gui;`、`#[cfg(feature = "cli")] pub mod cli;` 隔离模块。
- 两个入口共用的索引构建逻辑放在 `src/build.rs`（不打印 ANSI、不含界面代码）。
- `src/sys.rs` 的控制台相关 FFI 仅在 `cli` feature 下编译，`build.rs` 的 `build_quiet` 仅在 `gui` feature 下编译。

## 项目结构

```text
.
├── Cargo.toml                         # package = "rd-eversearch"，version 0.1.0，零第三方依赖
├── Cargo.lock
├── build.rs                           # GUI / CLI 构建时把图标资源对象链接进 exe
├── src/
│   ├── lib.rs                         # 库入口（crate：rd_eversearch），按 feature 导出 gui / cli
│   ├── bin/
│   │   ├── rd-eversearch.rs           # GUI 入口（仅 gui feature，Windows 子系统）
│   │   └── rd-eversearch-cli.rs       # CLI 入口（仅 cli feature，控制台子系统）
│   ├── gui.rs                         # 纯 Win32 图形界面（Apple SwiftUI 视觉语言）
│   ├── cli.rs                         # 命令行解析与交互循环
│   ├── install.rs                     # CLI 版 install / uninstall 子命令（旧版检测、自定义目录、HKCU 登记）
│   ├── build.rs                       # 两版共用的索引构建逻辑
│   ├── sys.rs                         # 最小 FFI + 盘符枚举 + 卷标读取
│   ├── mft.rs / walk.rs               # MFT 枚举 / 目录遍历回退
│   ├── index.rs / query.rs            # 扁平索引、查询解析与匹配
│   └── cache.rs                       # 二进制索引缓存读写
├── installer/                         # 独立安装 / 卸载程序 crate（零第三方依赖）
│   ├── Cargo.toml                     # version 0.1.0
│   ├── build.rs                       # 把安装器图标资源链接进 Setup exe
│   └── src/main.rs                    # 安装向导、自定义位置、旧版询问、过场动画、快捷方式、自删清理
├── packaging/
│   ├── RD-EverSearch.ico              # 多尺寸软件图标（16–256 px）
│   ├── RD-EverSearch.ico.obj          # 纯 Python 生成的 COFF 图标资源对象
│   ├── RD-EverSearch-icon-master.png  # 1024×1024 章鱼 FIND 透明圆角母版
│   ├── RD-EverSearch-icon-preview.png # 图标预览
│   ├── icon-source/selected-square.jpg # 选定的章鱼 FIND 方形视觉稿
│   └── RD-EverSearch-CLI-0.1.0/       # CLI zip 打包源（含 使用说明.txt）
├── scripts/
│   ├── build-dist.ps1                 # 一键构建 GUI / CLI / 安装程序 / dist
│   └── make_icon.py                   # 生成图标 ICO / 资源对象 / 预览图
├── dist/                              # 最终发行物：安装包、CLI zip、SHA256SUMS.txt
├── screenshots/                       # 安装 / 卸载向导截图
├── screenshot-home.png                # 主界面截图（启动首页）
├── LICENSE                            # MITNC-1.1 许可全文
├── ANTI-CLAUDE.md                     # 反克劳德声明（中英双语）
├── CHANGELOG.md                       # 更新日志
├── CONTRIBUTING.md                    # 贡献指南
├── SECURITY.md                        # 安全策略
├── .gitignore
└── .gitattributes
```

## 测试验证

| 验证项 | 结果 |
| --- | --- |
| 二进制隔离核查 | 图形版不含 `RD-EverSearch-CLI` / `交互命令行` / `--fresh` / CLI 帮助；CLI 版不含 `RDEverSearchMainWindowClass` / 图形窗口快捷键 / GDI 窗口代码；安装程序不含 CLI 内容 |
| 命令行版 | `RD-EverSearch-CLI.exe -V` 输出 `RD-EverSearch 0.1.0`；zip 解压后查询 `screenshot` 命中 589 项、约 30 ms；交互模式输入编号定位已实测（含空格与中文路径，资源管理器正确打开所在目录并选中目标文件） |
| CLI 安装与卸载 | `install` 交互输入自定义位置、`--dir` 指定自定义位置、默认位置覆盖更新、自定义位置旧版拒绝（不卸载则退出 1，旧文件保留）与同意（先卸载再安装）全部实测通过；`uninstall` 后程序、注册表和快捷方式清除 |
| 图形安装与卸载 | 含空格自定义路径 `…\custom apps\RD tool` 全链路通过；默认位置旧版询问覆盖、自定义位置旧版询问卸载（拒绝后保留旧文件且无法安装，同意后替换为新版）通过；过场动画、完成页、桌面/开始菜单快捷方式、HKCU 登记和卸载自清理全部通过 |
| 图形界面 | 150% DPI（首页客户区 1778×1114、结果页 1752×1114 物理像素）下 SwiftUI 风格首页与 `*.pdf` 五盘卡片结果页实测通过：两行式结果行（文件名 + 所在目录路径）、系统蓝焦点描边/光环、选中行蓝色胶囊与底部完整路径行显示正常；右键结果行弹出原生菜单（窗口类 `#32768`）；结果列卡片、计数胶囊与状态栏布局随 DPI 正常缩放 |
| 图标嵌入 | 章鱼 FIND 图标生成 16–256 px ICO 与 COFF 资源；GUI exe、CLI exe、Setup exe 以及 CLI zip 内的 `RD-EverSearch-CLI.exe` 提取图标一致；150% DPI 下向导表单、安装过场、完成页与 GUI 首页均显示同一图标，透明圆角无白边、无灰底框 |
| 单元测试 | `cargo test --release` 通过 |
| 一键构建 | `scripts/build-dist.ps1` 重建 GUI-only、CLI-only、安装程序、zip 和校验文件通过 |

## 已知限制

- 图形版启动时会在后台**增量补齐新增文件/新增目录**并写回缓存；这不是实时监听（未接入 USN Journal），不处理删除、改名和新的目录链接别名，这些情况按 `F5` 或运行 `RD-EverSearch-CLI.exe index` 全量重建清理。
- CLI 版默认只加载缓存做快速查询；需要把新文件纳入索引时请运行 `RD-EverSearch-CLI.exe index` 重建。
- 普通权限首次运行需要完整扫描一遍磁盘，之后从缓存秒开；后续图形版启动会在后台补齐新增项，非 NTFS 分区只能走目录遍历。
- MFT 枚举路径尚未在管理员权限的真实环境中验证，普通权限下自动使用目录遍历回退。
- 不支持正则表达式、文件内容全文搜索、大小/时间过滤。
- 按系统 DPI 缩放，不支持跨显示器动态切换 DPI。
- 安装程序未做代码签名，首次运行可能出现 SmartScreen 提示；也不包含自动更新。

## 许可与声明

本项目采用 **MIT + No Capture License（MITNC-1.1，SPDX：`LicenseRef-MITNC-1.1`）**，不是标准 MIT 许可：在 MIT 风格授权的基础上，明确把 Anthropic PBC 及其关联方、代表其行事的人员，以及 Claude、Claude Code、ClaudeBot 等产品、爬虫、自动化代理与内部研究模型排除在授权范围之外，并保留全部文本与数据挖掘权利。它属于 **source-available**（非 OSI 认证开源）；GitHub 会显示为 `Other` / 自定义许可，这是反克劳德条款带来的结果。

- 许可全文：[LICENSE](LICENSE)
- 反克劳德声明：[ANTI-CLAUDE.md](ANTI-CLAUDE.md)
- 更新日志：[CHANGELOG.md](CHANGELOG.md)
- 贡献指南：[CONTRIBUTING.md](CONTRIBUTING.md)（不接受 Claude / Claude Code / Anthropic 生成或代提交的贡献）
- 安全策略：[SECURITY.md](SECURITY.md)

仓库简介建议：`RD-EverSearch：基于 Rust 重写的轻量 Everything 替代品，纯 Win32 GUI + CLI 双发行版，按盘分列、毫秒级检索`。

建议 Topics：`rust`、`file-search`、`everything`、`windows`、`win32`、`cli`、`llm`。