//! 命令行版（RD-EverSearch-CLI.exe）的安装 / 卸载子命令。
//!
//! 只编译进 CLI 发行版（`cli` feature），不包含任何图形界面代码：
//!   RD-EverSearch-CLI.exe install [--dir <路径>] [--yes]
//!   RD-EverSearch-CLI.exe uninstall [--dir <路径>] [--yes]
//!
//! 安装前会检查旧版本：
//! - 默认位置已有旧版：询问是否覆盖更新，不同意则取消；
//! - 自定义位置或旧版在别处：询问是否先卸载旧版本，不同意则无法继续安装。

use std::ffi::c_void;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CLI_EXE_NAME: &str = "RD-EverSearch-CLI.exe";
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RD-EverSearch-CLI";
const DISPLAY_NAME: &str = "RD-EverSearch CLI — 轻量文件搜索命令行版";

type HKEY = isize;
const HKEY_CURRENT_USER: HKEY = 0xFFFF_FFFF_8000_0001u64 as isize;
const KEY_SET_VALUE: u32 = 0x0002;
const KEY_READ: u32 = 0x0002_0019;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        Reserved: u32,
        lpClass: *const u16,
        dwOptions: u32,
        samDesired: u32,
        lpSecurityAttributes: *mut c_void,
        phkResult: *mut HKEY,
        lpdwDisposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        Reserved: u32,
        dwType: u32,
        lpData: *const u8,
        cbData: u32,
    ) -> i32;
    fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        ulOptions: u32,
        samDesired: u32,
        phkResult: *mut HKEY,
    ) -> i32;
    fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *mut u32,
        lpType: *mut u32,
        lpData: *mut u8,
        lpcbData: *mut u32,
    ) -> i32;
    fn RegCloseKey(hKey: HKEY) -> i32;
    fn RegDeleteTreeW(hKey: HKEY, lpSubKey: *const u16) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Default)]
struct InstallOpts {
    dir: Option<String>,
    yes: bool,
    no_registry: bool,
}

fn parse_opts(args: &[String]) -> Result<InstallOpts, String> {
    let mut o = InstallOpts::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--yes" | "-y" => o.yes = true,
            "--no-registry" => o.no_registry = true,
            "--dir" => {
                let v = args.get(i + 1).ok_or_else(|| "--dir 需要一个路径参数".to_string())?;
                o.dir = Some(v.clone());
                i += 1;
            }
            _ if a.starts_with("--dir=") => {
                o.dir = Some(a["--dir=".len()..].to_string());
            }
            "-h" | "--help" => {
                print_install_help();
                std::process::exit(0);
            }
            _ => {
                return Err(format!("未知参数：{}（用法见 RD-EverSearch-CLI.exe install --help）", a));
            }
        }
        i += 1;
    }
    Ok(o)
}

fn print_install_help() {
    println!(
        "
安装 / 卸载命令行版：
  RD-EverSearch-CLI.exe install [选项]
      默认安装到 %LOCALAPPDATA%\\Programs\\RD-EverSearch-CLI，
      交互模式会提示输入自定义位置（直接回车使用默认）。
      选项：
        --dir <路径>      安装到自定义位置（不询问）
        --yes, -y         自动同意旧版本更新 / 卸载询问（非交互模式必填）
        --no-registry     不写入卸载登记（测试用）
  RD-EverSearch-CLI.exe uninstall [--dir <路径>] [--yes]
      卸载已安装的命令行版；默认从卸载登记读取安装位置。
"
    );
}

fn default_install_dir() -> PathBuf {
    if let Ok(lad) = std::env::var("LOCALAPPDATA") {
        if !lad.trim().is_empty() {
            return PathBuf::from(lad).join("Programs").join("RD-EverSearch-CLI");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("RD-EverSearch-CLI")))
        .unwrap_or_else(|| PathBuf::from("RD-EverSearch-CLI"))
}

fn expand_env_vars(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let name: String = chars[i + 1..i + 1 + end].iter().collect();
                if !name.is_empty() {
                    if let Ok(v) = std::env::var(&name) {
                        out.push_str(&v);
                        i = i + end + 2;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn path_key(p: &Path) -> String {
    p.display()
        .to_string()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

fn validate_dir(raw: &str) -> Result<PathBuf, String> {
    let s = expand_env_vars(raw.trim().trim_matches('"').trim());
    if s.is_empty() {
        return Err("安装位置不能为空".to_string());
    }
    if s.contains('<') || s.contains('>') || s.contains('|') || s.contains('?') || s.contains('*') {
        return Err("安装位置包含非法字符".to_string());
    }
    let p = PathBuf::from(&s);
    if !p.is_absolute() {
        return Err("请填写完整路径，例如 D:\\Apps\\RD-EverSearch-CLI".to_string());
    }
    if p.parent().is_none() {
        return Err("不能安装到磁盘根目录，请选择子文件夹".to_string());
    }
    let low = path_key(&p);
    if low == "c:\\windows" || low.starts_with("c:\\windows\\") {
        return Err("不能安装到 Windows 系统目录".to_string());
    }
    if p.exists() && !p.is_dir() {
        return Err("该路径已被同名文件占用，请换一个位置".to_string());
    }
    if p.display().to_string().len() > 220 {
        return Err("安装路径过长，请换一个更短的路径".to_string());
    }
    Ok(p)
}

fn read_reg_sz(name: &str) -> Option<String> {
    unsafe {
        let sub = wide(UNINSTALL_KEY);
        let mut hkey: HKEY = 0;
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let n = wide(name);
        let mut typ: u32 = 0;
        let mut buf = [0u16; 1024];
        let mut cb = (buf.len() * 2) as u32;
        let rc = RegQueryValueExW(
            hkey,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            buf.as_mut_ptr() as *mut u8,
            &mut cb,
        );
        RegCloseKey(hkey);
        if rc != 0 || (typ != REG_SZ && typ != 2) {
            return None;
        }
        let nchars = (cb as usize / 2).min(buf.len());
        let end = buf[..nchars].iter().position(|&c| c == 0).unwrap_or(nchars);
        if end == 0 {
            None
        } else {
            Some(String::from_utf16_lossy(&buf[..end]))
        }
    }
}

unsafe fn reg_set_sz(hkey: HKEY, name: &str, val: &str) -> Result<(), String> {
    let n = wide(name);
    let v = wide(val);
    let rc = RegSetValueExW(
        hkey,
        n.as_ptr(),
        0,
        REG_SZ,
        v.as_ptr() as *const u8,
        (v.len() * 2) as u32,
    );
    if rc != 0 {
        Err(format!("写入卸载登记失败（错误码 {}）", rc))
    } else {
        Ok(())
    }
}

unsafe fn reg_set_dword(hkey: HKEY, name: &str, val: u32) {
    let n = wide(name);
    let v = val.to_le_bytes();
    RegSetValueExW(hkey, n.as_ptr(), 0, REG_DWORD, v.as_ptr(), 4);
}

fn write_registry(dir: &Path) -> Result<(), String> {
    unsafe {
        let mut hkey: HKEY = 0;
        let sub = wide(UNINSTALL_KEY);
        let rc = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null_mut(),
            &mut hkey,
            std::ptr::null_mut(),
        );
        if rc != 0 {
            return Err(format!("创建卸载登记失败（错误码 {}）", rc));
        }
        let d = dir.display().to_string();
        let exe = format!("{}\\{}", d, CLI_EXE_NAME);
        let pairs = [
            ("DisplayName", DISPLAY_NAME.to_string()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
            ("Publisher", "maple".to_string()),
            ("InstallLocation", d.clone()),
            ("DisplayIcon", format!("{},0", exe)),
            ("UninstallString", format!("\"{}\" uninstall", exe)),
        ];
        let mut res = Ok(());
        for (k, v) in pairs {
            if let Err(e) = reg_set_sz(hkey, k, &v) {
                res = Err(e);
                break;
            }
        }
        if res.is_ok() {
            reg_set_dword(hkey, "NoModify", 1);
            reg_set_dword(hkey, "NoRepair", 1);
            reg_set_dword(hkey, "EstimatedSize", 900);
        }
        RegCloseKey(hkey);
        res
    }
}

fn remove_registry() {
    unsafe {
        let sub = wide(UNINSTALL_KEY);
        RegDeleteTreeW(HKEY_CURRENT_USER, sub.as_ptr());
    }
}

#[derive(Clone)]
struct OldCli {
    dir: PathBuf,
    version: String,
}

fn detect_old(target: &Path, default_dir: &Path) -> Vec<OldCli> {
    let reg_dir = read_reg_sz("InstallLocation").map(PathBuf::from);
    let reg_ver = read_reg_sz("DisplayVersion").unwrap_or_else(|| "旧版本".to_string());
    let mut candidates = vec![target.to_path_buf(), default_dir.to_path_buf()];
    if let Some(d) = &reg_dir {
        candidates.push(d.clone());
    }
    let mut out = Vec::new();
    for c in candidates {
        if !c.join(CLI_EXE_NAME).is_file() {
            continue;
        }
        if out.iter().any(|o: &OldCli| same_path(&o.dir, &c)) {
            continue;
        }
        let version = if reg_dir.as_ref().map(|d| same_path(d, &c)).unwrap_or(false) {
            reg_ver.clone()
        } else {
            "旧版本".to_string()
        };
        out.push(OldCli { dir: c, version });
    }
    out
}

fn ask_yes(prompt: &str, auto_yes: bool) -> bool {
    if auto_yes {
        println!("{} 是（--yes）", prompt);
        return true;
    }
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
        return false;
    }
    let s = line.trim().to_lowercase();
    !(s == "n" || s == "no" || s == "否" || s == "不")
}

fn prompt(msg: &str) -> Option<String> {
    print!("{}", msg);
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
        return None;
    }
    Some(line.trim().to_string())
}

/// 删除某个旧版安装目录；若旧版 CLI 正在运行，删除失败会返回错误并中止安装
fn uninstall_old_dir(dir: &Path, no_registry: bool) -> Result<(), String> {
    let exe = dir.join(CLI_EXE_NAME);
    if exe.is_file() {
        let cur = std::env::current_exe().ok();
        let running_here = cur.as_ref().map(|c| same_file(c, &exe)).unwrap_or(false);
        if running_here {
            // 正在从安装目录里的 CLI 执行 install：当前进程占用 exe，跳过删除自身，直接覆盖登记
        } else {
            fs::remove_file(&exe).map_err(|e| {
                format!(
                    "无法删除旧版本 {}：{}（旧版本 CLI 可能正在运行，请先关闭后重试）",
                    exe.display(),
                    e
                )
            })?;
        }
    }
    if !no_registry {
        remove_registry();
    }
    let _ = fs::remove_dir(dir);
    Ok(())
}

fn schedule_self_delete(dir: &Path, exe: &Path) {
    let bat = std::env::temp_dir().join("RD-EverSearch-CLI_uninstall_cleanup.bat");
    let content = format!(
        "@echo off\r\nping 127.0.0.1 -n 3 >nul\r\nfor /L %%i in (1,1,15) do (\r\n  del /f /q \"{exe}\" >nul 2>nul\r\n  rmdir \"{dir}\" >nul 2>nul\r\n  if not exist \"{exe}\" goto done\r\n  ping 127.0.0.1 -n 2 >nul\r\n)\r\n:done\r\ndel /f /q \"%~f0\" >nul 2>nul\r\n",
        exe = exe.display(),
        dir = dir.display()
    );
    if fs::write(&bat, content).is_ok() {
        let mut cmd = std::process::Command::new("cmd.exe");
        cmd.args(["/C", &bat.display().to_string()]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
}

fn do_install(target: &Path, no_registry: bool) -> Result<(), String> {
    fs::create_dir_all(target)
        .map_err(|e| format!("无法创建安装目录 {}：{}", target.display(), e))?;
    let dst = target.join(CLI_EXE_NAME);
    let cur = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{}", e))?;
    if !same_file(&cur, &dst) {
        fs::copy(&cur, &dst).map_err(|e| format!("无法写入 {}：{}", dst.display(), e))?;
    }
    if !no_registry {
        write_registry(target)?;
    }
    println!();
    println!("已安装 RD-EverSearch CLI {} 到：", env!("CARGO_PKG_VERSION"));
    println!("  {}", dst.display());
    println!("运行：\"{}\"", dst.display());
    println!("卸载：\"{}\" uninstall", dst.display());
    Ok(())
}

/// 入口：RD-EverSearch-CLI.exe install ...
pub fn run_install(args: &[String]) -> i32 {
    let opts = match parse_opts(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return 2;
        }
    };
    let default_dir = default_install_dir();
    let target = if let Some(d) = &opts.dir {
        match validate_dir(d) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{}", e);
                return 2;
            }
        }
    } else if opts.yes {
        default_dir.clone()
    } else {
        let display = default_dir.display().to_string();
        match prompt(&format!("安装位置 [默认: {}]（回车使用默认，或输入自定义完整路径）: ", display)) {
            Some(s) if !s.is_empty() => match validate_dir(&s) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{}", e);
                    return 2;
                }
            },
            Some(_) => default_dir.clone(),
            None => {
                eprintln!("未读取到输入，安装已取消");
                return 1;
            }
        }
    };

    let is_default = same_path(&target, &default_dir);
    let olds = detect_old(&target, &default_dir);
    if !olds.is_empty() {
        let old_at_target = olds.iter().find(|o| same_path(&o.dir, &target)).cloned();
        if is_default && old_at_target.is_some() {
            let old = old_at_target.unwrap();
            let msg = format!(
                "检测到旧版本 RD-EverSearch CLI {}（{}），是否覆盖更新？[Y/n] ",
                old.version,
                old.dir.display()
            );
            if !ask_yes(&msg, opts.yes) {
                eprintln!("已取消：未同意更新旧版本，安装未进行。");
                return 1;
            }
            for o in &olds {
                if !same_path(&o.dir, &target) {
                    if let Err(e) = uninstall_old_dir(&o.dir, opts.no_registry) {
                        eprintln!("{}", e);
                        return 1;
                    }
                }
            }
        } else {
            let desc = olds
                .iter()
                .map(|o| format!("{}（{}）", o.dir.display(), o.version))
                .collect::<Vec<_>>()
                .join("\n  ");
            let msg = format!(
                "检测到已安装旧版本 RD-EverSearch CLI：\n  {}\n是否先卸载旧版本再继续安装？选择“否”将无法继续安装 [Y/n] ",
                desc
            );
            if !ask_yes(&msg, opts.yes) {
                eprintln!("已取消：未卸载旧版本，无法继续安装。");
                return 1;
            }
            for o in &olds {
                if let Err(e) = uninstall_old_dir(&o.dir, opts.no_registry) {
                    eprintln!("{}", e);
                    return 1;
                }
            }
        }
    }

    match do_install(&target, opts.no_registry) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}", e);
            1
        }
    }
}

/// 入口：RD-EverSearch-CLI.exe uninstall ...
pub fn run_uninstall(args: &[String]) -> i32 {
    let opts = match parse_opts(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return 2;
        }
    };
    let target = if let Some(d) = &opts.dir {
        PathBuf::from(expand_env_vars(d.trim().trim_matches('"').trim()))
    } else if let Some(d) = read_reg_sz("InstallLocation") {
        PathBuf::from(d)
    } else {
        eprintln!("未找到 RD-EverSearch CLI 的卸载登记；请用 --dir <安装目录> 指定要卸载的位置。");
        return 1;
    };
    let exe = target.join(CLI_EXE_NAME);
    if !exe.is_file() {
        if !opts.no_registry {
            remove_registry();
        }
        println!("未在 {} 找到 {}，已清理卸载登记。", target.display(), CLI_EXE_NAME);
        return 0;
    }
    if !opts.yes {
        let msg = format!(
            "确定要卸载 {} 中的 RD-EverSearch CLI 吗？[Y/n] ",
            target.display()
        );
        if !ask_yes(&msg, false) {
            println!("已取消卸载。");
            return 1;
        }
    }
    if !opts.no_registry {
        remove_registry();
    }
    let cur = std::env::current_exe().ok();
    let running_here = cur.as_ref().map(|c| same_file(c, &exe)).unwrap_or(false);
    if running_here {
        schedule_self_delete(&target, &exe);
        println!("已卸载 RD-EverSearch CLI（当前进程退出后会自动清理文件）。");
        return 0;
    }
    if let Err(e) = fs::remove_file(&exe) {
        eprintln!("无法删除 {}：{}（可能正在运行，请先关闭）", exe.display(), e);
        return 1;
    }
    let _ = fs::remove_dir(&target);
    println!("已卸载 RD-EverSearch CLI：{}", target.display());
    0
}