//! 命令行 / 交互模式（RD-EverSearch-CLI.exe）。索引加载复用 crate::build，不含任何图形界面代码。

use crate::build::{self, BuildOpts};
use crate::index::{Index, Source};
use crate::query::{Hit, Query};
use crate::{cache, query, sys};
use std::io::{self, BufRead, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static COLOR: AtomicBool = AtomicBool::new(false);

#[inline]
fn colored() -> bool {
    COLOR.load(Ordering::Relaxed)
}

/// 用 ANSI 转义给文字上色；控制台不支持时原样返回
fn paint(code: &str, s: &str) -> String {
    if colored() {
        format!("\x1b[{}m{}\x1b[0m", code, s)
    } else {
        s.to_string()
    }
}

#[derive(Clone)]
pub(crate) struct Opts {
    pub(crate) drives: Vec<String>,
    pub(crate) use_cache: bool,
    pub(crate) save_cache: bool,
    pub(crate) verbose: bool,
}

impl Opts {
    fn b(&self) -> BuildOpts {
        BuildOpts {
            use_cache: self.use_cache,
            save_cache: self.save_cache,
            verbose: self.verbose,
        }
    }
}

pub fn run(raw_args: Vec<String>) {
    let ansi = sys::init_console();
    COLOR.store(ansi, Ordering::Relaxed);

    // 安装 / 卸载子命令（CLI-only 模块，不涉及任何图形界面）
    if let Some(a0) = raw_args.first() {
        match a0.as_str() {
            "install" => {
                let code = crate::install::run_install(&raw_args[1..]);
                if code != 0 {
                    std::process::exit(code);
                }
                return;
            }
            "uninstall" => {
                let code = crate::install::run_uninstall(&raw_args[1..]);
                if code != 0 {
                    std::process::exit(code);
                }
                return;
            }
            _ => {}
        }
    }

    let mut sub: Option<String> = None;
    let mut args: &[String] = &raw_args;
    if let Some(a0) = args.first() {
        match a0.as_str() {
            "index" | "find" | "search" | "cli" | "help" | "--help" | "-h" | "-V" | "--version" => {
                sub = Some(a0.clone());
                args = &args[1..];
            }
            _ => {}
        }
    }
    match sub.as_deref() {
        Some("help") | Some("--help") | Some("-h") => {
            print_help();
            return;
        }
        Some("-V") | Some("--version") => {
            println!("RD-EverSearch {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("cli") => {
            // 强制进入交互式命令行（即使后面跟了关键词）
            args = &[];
        }
        _ => {}
    }

    let mut drives_opt: Option<Vec<String>> = None;
    let mut fresh = false;
    let mut use_cache = true;
    let mut all = false;
    let mut limit_opt: Option<usize> = None;
    let mut q_tokens: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--fresh" | "-f" => fresh = true,
            "--no-cache" => use_cache = false,
            "--all" | "-a" => all = true,
            "--limit" | "-n" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
                    limit_opt = Some(v);
                    i += 1;
                }
            }
            "--drives" | "--drive" | "-d" => {
                if let Some(v) = args.get(i + 1) {
                    drives_opt = Some(build::parse_drives(v));
                    i += 1;
                }
            }
            _ if a.starts_with("--limit=") => {
                limit_opt = a["--limit=".len()..].parse::<usize>().ok();
            }
            _ if a.starts_with("--drives=") => {
                drives_opt = Some(build::parse_drives(&a["--drives=".len()..]));
            }
            _ => q_tokens.push(a.to_string()),
        }
        i += 1;
    }

    let drives = drives_opt.unwrap_or_else(|| {
        let d = sys::fixed_drives();
        if d.is_empty() {
            eprintln!("未找到本地固定磁盘");
            std::process::exit(1);
        }
        d
    });
    if drives.is_empty() {
        eprintln!("--drives 参数为空");
        std::process::exit(2);
    }

    let is_index_cmd = sub.as_deref() == Some("index");
    let is_oneshot = !is_index_cmd && !q_tokens.is_empty();
    let opts = Opts {
        drives: drives.clone(),
        use_cache: use_cache && !is_index_cmd,
        save_cache: true,
        verbose: !is_oneshot,
    };

    // ---------- 子命令：RD-EverSearch-CLI.exe index ----------
    if is_index_cmd {
        let t0 = Instant::now();
        let mut indexes = Vec::new();
        for d in &drives {
            indexes.push(build::build_one(d, true, &opts.b()));
        }
        println!();
        println!(
            "{} {:.2}s",
            paint("1;32", "索引完成，总耗时"),
            t0.elapsed().as_secs_f64()
        );
        summarize(&indexes);
        println!("缓存目录: {}", cache::cache_dir().display());
        return;
    }

    // ---------- 一次性搜索：RD-EverSearch-CLI.exe [find] 关键词... ----------
    if is_oneshot {
        let q = Query::parse(&q_tokens.join(" "));
        if q.is_empty() {
            eprintln!("空查询");
            std::process::exit(2);
        }
        let mut indexes = Vec::new();
        for d in &drives {
            indexes.push(build::build_one(d, fresh, &opts.b()));
        }
        let lim = limit_opt.unwrap_or(100);
        let cap = if all { 2_000_000 } else { lim.clamp(1, 2_000_000) };
        let t0 = Instant::now();
        let (hits, total) = query::run_search(&indexes, &q, cap);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;

        let out = io::stdout();
        {
            let mut w = io::BufWriter::new(out.lock());
            for h in &hits {
                let _ = writeln!(w, "{}", indexes[h.d as usize].path_of(h.i as usize));
            }
            let _ = w.flush();
        }
        if total == 0 {
            eprintln!("未找到匹配项（耗时 {:.1} ms）", ms);
            std::process::exit(1);
        }
        if total > hits.len() {
            eprintln!(
                "共 {} 项，已显示 {} 项（耗时 {:.1} ms）；加 --all 查看全部，或 --limit N 调整数量",
                commas(total),
                commas(hits.len()),
                ms
            );
        }
        return;
    }

    // ---------- 交互模式 ----------
    println!(
        "{}",
        paint(
            "1;36",
            &format!("RD-EverSearch {} — Rust × 大模型 轻量文件搜索（Everything 思路）", env!("CARGO_PKG_VERSION"))
        )
    );
    let mut indexes = Vec::new();
    for d in &drives {
        indexes.push(build::build_one(d, fresh, &opts.b()));
    }
    print_banner_tail(&indexes);
    interactive(&mut indexes, &opts);
}

fn print_banner_tail(indexes: &[Index]) {
    let total: usize = indexes.iter().map(|i| i.len()).sum();
    let bytes: usize = indexes.iter().map(|i| i.approx_bytes()).sum();
    println!(
        "合计 {} 项，索引数据约 {:.1} MB，进程内存 {:.1} MB",
        paint("1;33", &commas(total)),
        bytes as f64 / 1048576.0,
        sys::working_set_mb()
    );
    if indexes.iter().any(|i| i.source == Source::Walk) {
        println!(
            "{}",
            paint(
                "33",
                "提示: 存在「目录遍历」回退索引 — 以管理员身份运行本程序可启用 MFT 秒级索引（:r 重建）"
            )
        );
    }
    println!("{}", paint("90", "直接输入关键词回车搜索；:help 查看命令；:q 退出"));
    println!();
}

fn summarize(indexes: &[Index]) {
    for idx in indexes {
        let src = match idx.source {
            Source::Mft => paint("32", "MFT "),
            Source::Walk => paint("33", "遍历"),
            Source::Cache => paint("36", "缓存"),
        };
        println!(
            "  {} {:<3} {:>12} 项  数据约 {:>6.1} MB  {}",
            src,
            idx.drive,
            commas(idx.len()),
            idx.approx_bytes() as f64 / 1048576.0,
            paint("90", &format!("建索引 {:.3}s", idx.build_ms as f64 / 1000.0))
        );
    }
    println!("进程内存 {:.1} MB", sys::working_set_mb());
}

fn print_help() {
    println!(
        "\
RD-EverSearch {} — Rust × 大模型 轻量文件搜索命令行版（NTFS MFT 索引 + 内存毫秒搜索）

用法:
  RD-EverSearch-CLI.exe                 进入交互式命令行搜索
  RD-EverSearch-CLI.exe <关键词...>     一次性搜索，每行输出一个完整路径（可管道）
  RD-EverSearch-CLI.exe find [选项] <关键词...>  同上，显式写法
  RD-EverSearch-CLI.exe index [选项]    重新建立全部盘索引并写入缓存
  RD-EverSearch-CLI.exe install [选项]  安装到默认位置或自定义位置（会检查并询问旧版本）
  RD-EverSearch-CLI.exe uninstall [选项] 卸载已安装的命令行版
  RD-EverSearch-CLI.exe <关键词> --all  输出全部命中（默认最多 100 条）
  RD-EverSearch-CLI.exe -h | --help     显示本帮助
  RD-EverSearch-CLI.exe -V | --version  显示版本

查询语法:
  多个词用空格分隔，必须同时满足      例: report 2026
  通配符 * 和 ?                       例: *.rs   setup?.exe
  ext:rs  ext:rs,exe                  按扩展名过滤
  is:dir  is:file                     只看目录 / 只看文件
  path:xxx  或含 \\ 的词               在完整路径中匹配   例: path:\\src\\main
  -xxx  -ext:tmp                      排除包含 xxx 的 / 排除某扩展名
  \".gitignore\" 这类没有扩展名的点文件直接按名字搜即可

选项:
  --fresh, -f         忽略磁盘缓存，强制重新扫描
  --no-cache          不读取缓存（仍会写缓存）
  --drives C,D        只索引指定盘符
  --limit N, -n N     限制条数（一次性搜索默认 100）
  --all, -a           一次性搜索输出全部命中
  install --dir <路径>   安装命令行版到自定义位置（默认 %LOCALAPPDATA%\\Programs\\RD-EverSearch-CLI）
  install --yes       自动同意旧版本更新 / 卸载询问（非交互安装用）

交互命令行:
  输入关键词回车        搜索并显示前 60 条
  输入结果编号          在资源管理器中定位该文件/目录
  :limit N             修改显示条数上限
  :r                   重新建立索引（忽略缓存）
  :i                   查看各盘索引信息
  :h                   本帮助
  :q                   退出

说明:
  以管理员身份运行时会直接枚举 NTFS MFT，全盘索引通常 1 秒内完成；
  非管理员时自动回退为多线程目录遍历并写入 %LOCALAPPDATA%\\RD-EverSearch 缓存，下次启动秒开。
",
        env!("CARGO_PKG_VERSION")
    );
}

// ============================ 交互模式 ============================

fn interactive(indexes: &mut Vec<Index>, opts: &Opts) {
    let mut last: Vec<Hit> = Vec::new();
    let mut limit: usize = 60;

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("{} ", paint("1;32", "RD-EverSearch ›"));
        let _ = io::stdout().flush();
        let line = match lines.next() {
            Some(Ok(l)) => l,
            _ => break,
        };
        let s = line.trim();
        if s.is_empty() {
            continue;
        }
        if let Some(rest) = s.strip_prefix(':') {
            let mut it = rest.splitn(2, char::is_whitespace);
            let cmd = it.next().unwrap_or("").to_lowercase();
            let arg = it.next().unwrap_or("").trim();
            match cmd.as_str() {
                "q" | "quit" | "exit" => break,
                "h" | "help" | "?" => print_help(),
                "r" | "refresh" | "reindex" => {
                    let t0 = Instant::now();
                    let mut rebuilt = Vec::with_capacity(opts.drives.len());
                    for d in &opts.drives {
                        rebuilt.push(build::build_one(d, true, &opts.b()));
                    }
                    *indexes = rebuilt;
                    last.clear();
                    println!(
                        "{} {:.2}s",
                        paint("1;32", "索引已重建，耗时"),
                        t0.elapsed().as_secs_f64()
                    );
                    summarize(indexes);
                }
                "i" | "info" => {
                    summarize(indexes);
                }
                "limit" => {
                    if let Ok(n) = arg.parse::<usize>() {
                        if n > 0 {
                            limit = n;
                            println!("显示上限设为 {}", limit);
                        }
                    } else {
                        println!("用法: :limit 100");
                    }
                }
                "o" | "open" => {
                    if let Ok(n) = arg.parse::<usize>() {
                        open_hit(indexes, &last, n);
                    } else {
                        println!("用法: :o 编号（也可直接输入编号）");
                    }
                }
                "" => {}
                _ => println!("未知命令 :{}，输入 :help 查看帮助", cmd),
            }
            continue;
        }
        if s.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = s.parse::<usize>() {
                open_hit(indexes, &last, n);
            }
            continue;
        }

        let q = Query::parse(s);
        if q.is_empty() {
            println!(
                "{}",
                paint("33", "请输入关键词（例如 *.rs、report、ext:png is:dir）")
            );
            continue;
        }
        let cap = (limit.saturating_mul(20)).clamp(2_000, 200_000);
        let t0 = Instant::now();
        let (hits, total) = query::run_search(indexes, &q, cap);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        print_results(indexes, &q, &hits, total, limit, ms);
        last = hits;
    }
    println!("{}", paint("90", "再见"));
}

fn open_hit(indexes: &[Index], hits: &[Hit], n: usize) {
    if n == 0 || n > hits.len() {
        println!(
            "{}",
            paint("33", "编号超出范围：先搜索，再输入结果列表里的编号")
        );
        return;
    }
    let h = hits[n - 1];
    let path = indexes[h.d as usize].path_of(h.i as usize);
    // explorer 的 /select 使用自己的引号规则：参数必须原样传入，
    // 不能用 Command::arg 再转义一次，否则 explorer 会忽略 /select 并打开默认的桌面/文档目录。
    let arg = format!("/select,\"{}\"", path);
    match std::process::Command::new("explorer.exe").raw_arg(arg).spawn() {
        Ok(_) => println!("{} {}", paint("32", "已在资源管理器中定位:"), path),
        Err(e) => println!("{} {}", paint("31", "打开失败:"), e),
    }
}

fn print_results(indexes: &[Index], q: &Query, hits: &[Hit], total: usize, limit: usize, ms: f64) {
    if total == 0 {
        println!("{}\n", paint("90", &format!("未找到匹配项（耗时 {:.1} ms）", ms)));
        return;
    }
    let show = hits.len().min(limit);
    let tail = if total > show {
        format!("，显示前 {} 项（:limit N 调大）", show)
    } else {
        String::new()
    };
    println!(
        "{} {} 项，耗时 {:.1} ms{}",
        paint("1;36", "找到"),
        paint("1;33", &commas(total)),
        ms,
        paint("90", &tail)
    );

    let out = io::stdout();
    let mut w = io::BufWriter::new(out.lock());
    for (k, h) in hits.iter().take(show).enumerate() {
        let idx = &indexes[h.d as usize];
        let i = h.i as usize;
        let path = idx.path_of(i);
        let is_dir = idx.is_dir(i);
        let size_str = if is_dir {
            "<DIR>".to_string()
        } else {
            match std::fs::metadata(&path) {
                Ok(m) => fmt_size(m.len()),
                Err(_) => "-".to_string(),
            }
        };
        let badge = if is_dir {
            paint("1;34", "D")
        } else {
            paint("32", "F")
        };
        let shown_path = highlight_path(&path, &idx.names[i], q);
        let num = paint("90", &format!("{:>4}", k + 1));
        let _ = writeln!(w, "{}  {}  {:>10}  {}", num, badge, size_str, shown_path);
    }
    let _ = w.flush();
    drop(w);
    if total > show {
        println!(
            "{}",
            paint("90", &format!("… 另有 {} 项未显示", commas(total - show)))
        );
    }
    println!();
}

/// 在完整路径中高亮命中的文件名子串（仅对第一个子串词生效）
fn highlight_path(path: &str, name: &str, q: &Query) -> String {
    if !colored() || name.is_empty() || !path.ends_with(name) {
        return path.to_string();
    }
    let mut needle: Option<&str> = None;
    for t in &q.name_terms {
        if let query::Term::Sub(s) = t {
            needle = Some(s.as_str());
            break;
        }
    }
    let Some(needle) = needle else {
        return path.to_string();
    };
    if needle.is_empty() {
        return path.to_string();
    }
    let name_start = path.len() - name.len();
    let Some((a, b)) = ci_find_span(name, needle) else {
        return path.to_string();
    };
    let mut out = String::with_capacity(path.len() + 16);
    out.push_str(&path[..name_start + a]);
    out.push_str("\x1b[1;33m");
    out.push_str(&path[name_start + a..name_start + b]);
    out.push_str("\x1b[0m");
    out.push_str(&path[name_start + b..]);
    out
}

/// 不区分大小写地找 needle 在 hay 中的字节区间（映射回原串位置）
fn ci_find_span(hay: &str, needle: &str) -> Option<(usize, usize)> {
    let hl = hay.to_lowercase();
    let nl = needle.to_lowercase();
    if hl.len() == hay.len() {
        let p = hl.find(&nl)?;
        return Some((p, p + nl.len()));
    }
    // 小写化改变长度（极少数 Unicode 字符）：逐字符建映射
    let mut map: Vec<(usize, usize)> = Vec::new();
    let mut hl2 = String::new();
    for (oi, ch) in hay.char_indices() {
        map.push((hl2.len(), oi));
        for lc in ch.to_lowercase() {
            hl2.push(lc);
        }
    }
    let p = hl2.find(&nl)?;
    let end = p + nl.len();
    let start_o = map
        .iter()
        .rev()
        .find(|(lb, _)| *lb <= p)
        .map(|(_, o)| *o)
        .unwrap_or(0);
    let end_o = map
        .iter()
        .find(|(lb, _)| *lb >= end)
        .map(|(_, o)| *o)
        .unwrap_or(hay.len());
    Some((start_o, end_o))
}

// ============================ 小工具 ============================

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

fn fmt_size(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if f < K {
        format!("{} B", n)
    } else if f < K * K {
        format!("{:.1} KB", f / K)
    } else if f < K * K * K {
        format!("{:.1} MB", f / (K * K))
    } else {
        format!("{:.2} GB", f / (K * K * K))
    }
}