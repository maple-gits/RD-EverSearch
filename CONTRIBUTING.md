# 贡献指南

感谢愿意改进 `RD-EverSearch`！提交任何贡献前，请先阅读 [LICENSE](LICENSE) 与 [反克劳德声明](ANTI-CLAUDE.md)。

## 参与前提

- 本项目采用 **MIT + No Capture License (MITNC-1.1)**，提交贡献即视为同意以相同许可发布你的贡献，并同意保留 LICENSE 与反克劳德声明。
- **不接受**由 Claude / Claude Code / Anthropic 系列模型生成、改写或代提交的 Issue、PR、补丁、Commit 与评论（详见 [ANTI-CLAUDE.md](ANTI-CLAUDE.md)）。使用了其他工具请如实说明，这不影响正常贡献。
- 欢迎所有独立开发者、学生与研究者；提交前请先确认不是替 Anthropic 及其关联方工作或转交本项目的贡献。

## 提交 Issue

- Bug 反馈请注明：Windows 版本、DPI 缩放、使用的是图形版还是命令行版、复现步骤、期望结果与实际结果（截图更佳）。
- 索引 / 搜索速度问题请注明盘符、文件系统（NTFS / exFAT）、是否管理员运行、索引规模（`RD-EverSearch-CLI.exe :i` 可查看缓存信息）。
- 功能建议请描述使用场景；本项目的定位是**轻量、零依赖、毫秒级文件名搜索**，不引入第三方 crate。

## 提交 Pull Request

1. 先开 Issue 对齐方案，避免大改后被拒。
2. 保持**零第三方依赖**（`Cargo.toml` 的 `[dependencies]` 为空）。
3. 不破坏两个版本的隔离：GUI 代码只能出现在 `gui` feature 下，CLI 代码只能出现在 `cli` feature 下；共用逻辑放 `src/build.rs`、`src/index.rs`、`src/query.rs`、`src/cache.rs`、`src/mft.rs`、`src/walk.rs`。
4. 提交前在本地执行：

   ```powershell
   cargo test --release
   pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
   ```

   并确认 `dist/` 两个发行物的体积没有明显膨胀、两版二进制仍不含对方内容。
5. 在 PR 描述中写明改动点、测试方式与结果；界面改动请附 `screenshots/` 下的前后对比截图。

## 提交信息

推荐使用 Conventional Commits 风格：`feat:` / `fix:` / `docs:` / `refactor:` / `chore:`，例如 `fix(gui): 修复 150% DPI 下按钮重叠`。

## 代码风格

- Rust 2021 edition，保持现有模块划分与中文注释风格
- Win32 FFI 集中在 `src/sys.rs` 与 `installer/src/main.rs`，不新增外部 crate
- 文档与界面文案使用简体中文，平实直白