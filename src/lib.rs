//! RD-EverSearch — Rust × 大模型 的轻量文件搜索（0.1.0 发行版）
//!
//! 原理：直接通过 FSCTL_ENUM_USN_DATA 读取 NTFS 的 MFT（主文件表），一次性拿到全盘
//! 文件名与目录树关系，在内存里建扁平索引，之后的搜索只是纯内存扫描，毫秒级返回。
//! 没有管理员权限或分区不是 NTFS 时，自动回退到目录遍历并写入磁盘缓存，
//! 下次启动直接加载缓存，同样可以秒开。
//!
//! 两个发行版彻底分开（Cargo feature）：
//! - `gui`：只编译图形界面版 RD-EverSearch.exe 需要的模块（`gui` + 引擎），不含任何命令行交互代码
//! - `cli`：只编译命令行版 RD-EverSearch-CLI.exe 需要的模块（`cli` + 引擎），不含任何图形窗口代码

pub mod build;
pub mod cache;
#[cfg(feature = "cli")]
pub mod cli;
#[cfg(feature = "cli")]
pub mod install;
#[cfg(feature = "gui")]
pub mod gui;
pub mod index;
pub mod mft;
pub mod query;
pub mod sys;
pub mod walk;