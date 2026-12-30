//! 索引构建引擎：GUI 与 CLI 共用的底层（只管读缓存 / 扫盘 / 建索引 / 写缓存）。
//!
//! 这里不包含任何界面绘制或终端交互代码，保证两个发行版各自只带自己那一半。

use crate::index::{Index, Source};
use crate::{cache, mft, sys, walk};
use std::time::Instant;

#[derive(Clone, Copy)]
pub(crate) struct BuildOpts {
    pub(crate) use_cache: bool,
    pub(crate) save_cache: bool,
    pub(crate) verbose: bool,
}

/// GUI 后台线程使用：静默加载缓存 / 建索引（不向终端输出任何内容）
#[cfg(feature = "gui")]
pub(crate) fn build_quiet(drive: &str, fresh: bool) -> Index {
    let opts = BuildOpts {
        use_cache: true,
        save_cache: true,
        verbose: false,
    };
    build_one(drive, fresh, &opts)
}

/// 解析 `--drives C,D` 的盘符列表，形如 `["C:", "D:"]`
pub fn parse_drives(s: &str) -> Vec<String> {
    s.split(',')
        .map(|x| {
            let t = x.trim().trim_end_matches('\\').trim_end_matches('/').to_ascii_uppercase();
            if t.is_empty() {
                String::new()
            } else if t.len() == 1 && t.as_bytes()[0].is_ascii_alphabetic() {
                format!("{}:", t)
            } else {
                t
            }
        })
        .filter(|x| !x.is_empty())
        .collect()
}

/// 加载缓存或现场建立单个盘的索引（verbose 时打印进度，供 CLI 使用）
pub(crate) fn build_one(drive: &str, fresh: bool, opts: &BuildOpts) -> Index {
    if opts.use_cache && !fresh {
        if let Some(idx) = cache::load(drive) {
            if opts.verbose {
                println!(
                    "  缓存 {:<3} {:>12} 项  {:>6.3}s  保存于 {}前",
                    drive,
                    commas(idx.len()),
                    idx.build_ms as f64 / 1000.0,
                    fmt_age(cache::now_unix().saturating_sub(idx.saved_at))
                );
            }
            return idx;
        }
    }

    let t0 = Instant::now();
    let mut idx = if mft::is_ntfs(drive) {
        match mft::read_mft(drive) {
            Ok(recs) => Index::from_records(drive, recs),
            Err(code) => {
                if opts.verbose {
                    if code == sys::ERROR_ACCESS_DENIED {
                        eprintln!(
                            "  提示 {} 直接读 MFT 被系统拒绝（需要管理员权限），本次改用目录遍历",
                            drive
                        );
                    } else {
                        eprintln!(
                            "  提示 {} MFT 枚举失败（错误码 {}），本次改用目录遍历",
                            drive, code
                        );
                    }
                    println!("  …    {:<3} 正在目录遍历（回退方案，首次较慢）...", drive);
                }
                walk::walk_drive(drive)
            }
        }
    } else {
        if opts.verbose {
            println!("  …    {:<3} 非 NTFS 分区，使用目录遍历...", drive);
        }
        walk::walk_drive(drive)
    };

    // 统一为目录符号链接 / junction 追加「链接路径」别名子树：
    // 让软链接路径和本地真实路径都能被检索到，同时避免死循环。
    walk::expand_reparse_dirs(&mut idx);

    if opts.verbose {
        let src = match idx.source {
            Source::Mft => "MFT ",
            Source::Walk => "遍历",
            Source::Cache => "缓存",
        };
        println!(
            "  {} {:<3} {:>12} 项  {:>6.3}s  索引约占 {:.1} MB",
            src,
            drive,
            commas(idx.len()),
            t0.elapsed().as_secs_f64(),
            idx.approx_bytes() as f64 / 1048576.0
        );
    }
    if opts.save_cache {
        let _ = cache::save(&idx);
    }
    idx
}

fn commas(n: usize) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*b as char);
    }
    out
}

fn fmt_age(secs: u64) -> String {
    if secs < 60 {
        format!("{} 秒", secs)
    } else if secs < 3600 {
        format!("{} 分钟", secs / 60)
    } else if secs < 86400 {
        format!("{} 小时", secs / 3600)
    } else {
        format!("{} 天", secs / 86400)
    }
}