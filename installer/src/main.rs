//! RD-EverSearch 图形界面版安装程序（v1.0.0，纯 Win32/GDI，零第三方依赖）
//!
//! 一个 exe 干两件事：
//! - 双击 = 安装向导：把内嵌的图形界面版 RD-EverSearch.exe 装到 `%LOCALAPPDATA%\Programs\RD-EverSearch`，
//!   创建桌面 / 开始菜单快捷方式，写入当前用户的卸载登记，并启动 RD-EverSearch；
//! - 安装目录里的 `uninstall.exe`（就是本程序的副本）= 卸载向导：移除程序、快捷方式与登记，保留搜索缓存。
//!
//! 本安装程序只内嵌图形界面版 RD-EverSearch.exe，不包含任何命令行版本组件。
//! 内部参数（自动化测试用）：--silent --dir= --desktop-dir= --start-dir= --no-shortcuts --no-registry --no-launch --uninstall
#![windows_subsystem = "windows"]
#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};

const APP_EXE: &[u8] = include_bytes!("../staging/RD-EverSearch.exe");
const VERSION: &str = "1.0.0";
const DISPLAY_NAME: &str = "RD-EverSearch — 轻量文件搜索";
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RD-EverSearch";

type HWND = isize;
type HINSTANCE = isize;
type HDC = isize;
type HFONT = isize;
type HBRUSH = isize;
type HPEN = isize;
type HICON = isize;
type HCURSOR = isize;
type HMENU = isize;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: u32,
    style: u32,
    lpfnWndProc: usize,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: WPARAM,
    lParam: LPARAM,
    time: u32,
    pt: POINT,
    lPrivate: u32,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: i32,
    rcPaint: RECT,
    fRestore: i32,
    fIncUpdate: i32,
    rgbReserved: [u8; 32],
}

#[repr(C)]
struct GUID {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

const CLSID_SHELLLINK: GUID = GUID {
    d1: 0x0002_1401,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_ISHELLLINKW: GUID = GUID {
    d1: 0x0002_14F9,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IPERSISTFILE: GUID = GUID {
    d1: 0x0000_010B,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    fn TranslateMessage(lpMsg: *const MSG) -> i32;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn DestroyWindow(hWnd: HWND) -> i32;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> i32;
    fn UpdateWindow(hWnd: HWND) -> i32;
    fn MoveWindow(hWnd: HWND, X: i32, Y: i32, nWidth: i32, nHeight: i32, bRepaint: i32) -> i32;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> i32;
    fn AdjustWindowRectEx(lpRect: *mut RECT, dwStyle: u32, bMenu: i32, dwExStyle: u32) -> i32;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> i32;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: i32) -> i32;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> i32;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(hDC: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: u32) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn SystemParametersInfoW(uiAction: u32, uiParam: u32, pvParam: *mut c_void, fWinIni: u32) -> i32;
    fn SetForegroundWindow(hWnd: HWND) -> i32;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn GetModuleHandleW(lpModuleName: *const u16) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        pszFaceName: *const u16,
    ) -> HFONT;
    fn SelectObject(hdc: HDC, h: isize) -> isize;
    fn DeleteObject(ho: isize) -> i32;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: u32) -> HPEN;
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> i32;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> i32;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: HDC, lpString: *const u16, c: i32, psizl: *mut SIZE) -> i32;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> isize;
    fn BitBlt(
        hdcDest: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: HDC,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    fn DeleteDC(hdc: HDC) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> HINSTANCE;
    fn SHGetFolderPathW(hwnd: HWND, csidl: i32, hToken: isize, dwFlags: u32, pszPath: *mut u16) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hKey: isize,
        lpSubKey: *const u16,
        Reserved: u32,
        lpClass: *const u16,
        dwOptions: u32,
        samDesired: u32,
        lpSecurityAttributes: *mut c_void,
        phkResult: *mut isize,
        lpdwDisposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        hKey: isize,
        lpValueName: *const u16,
        Reserved: u32,
        dwType: u32,
        lpData: *const u8,
        cbData: u32,
    ) -> i32;
    fn RegCloseKey(hKey: isize) -> i32;
    fn RegDeleteTreeW(hKey: isize, lpSubKey: *const u16) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut c_void, dwCoInit: u32) -> i32;
    fn CoCreateInstance(
        rclsid: *const GUID,
        pUnkOuter: *mut c_void,
        dwClsContext: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32;
}

// ---------- 常量 ----------
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;

const GWLP_USERDATA: i32 = -21;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const CS_VREDRAW: u32 = 0x1;
const CS_HREDRAW: u32 = 0x2;
const SW_SHOWNORMAL: i32 = 1;
const SW_HIDE: i32 = 0;

const DT_LEFT: u32 = 0x0;
const DT_RIGHT: u32 = 0x2;
const DT_CENTER: u32 = 0x1;
const DT_VCENTER: u32 = 0x4;
const DT_WORDBREAK: u32 = 0x10;
const DT_SINGLELINE: u32 = 0x20;
const DT_NOPREFIX: u32 = 0x800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const LOGPIXELSX: i32 = 88;
const SPI_GETWORKAREA: u32 = 0x0030;

const HKEY_CURRENT_USER: isize = 0xFFFF_FFFF_8000_0001u64 as isize;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;

const COINIT_APARTMENTTHREADED: u32 = 0x2;
const CLSCTX_INPROC_SERVER: u32 = 1;
const CSIDL_PROGRAMS: i32 = 0x0002;
const CSIDL_DESKTOPDIRECTORY: i32 = 0x0010;

const VK_RETURN: i32 = 0x0D;
const VK_ESCAPE: i32 = 0x1B;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}
const C_BG: u32 = rgb(242, 243, 245);
const C_CARD: u32 = rgb(255, 255, 255);
const C_INK: u32 = rgb(17, 24, 39);
const C_MUTED: u32 = rgb(107, 114, 128);
const C_HAIR: u32 = rgb(229, 231, 235);
const C_PANEL: u32 = rgb(255, 255, 255);
const C_PANEL_HOVER: u32 = rgb(244, 245, 247);
const C_ACCENT: u32 = rgb(222, 73, 43);
const C_ACCENT_DARK: u32 = rgb(190, 58, 32);

// 100% DPI 下的基准尺寸
const WIN_W: i32 = 600;
const WIN_H: i32 = 420;
const PAD: i32 = 36;
const BTN_W: i32 = 132;
const BTN_H: i32 = 42;
const BTN2_W: i32 = 84;
const CHK_SIZE: i32 = 18;

const FACE_DISPLAY: &str = "Segoe UI Variable Display";
const FACE_TEXT: &str = "Segoe UI Variable Text";

// ---------- 命令行参数（内部测试开关） ----------
#[derive(Clone, Default)]
struct Opts {
    dir: Option<String>,
    desktop_dir: Option<String>,
    start_dir: Option<String>,
    silent: bool,
    no_shortcuts: bool,
    no_registry: bool,
    no_launch: bool,
    uninstall: bool,
}

fn parse_opts(args: &[String]) -> Opts {
    let mut o = Opts::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--silent" => o.silent = true,
            "--no-shortcuts" => o.no_shortcuts = true,
            "--no-registry" => o.no_registry = true,
            "--no-launch" => o.no_launch = true,
            "--uninstall" => o.uninstall = true,
            "--dir" | "--desktop-dir" | "--start-dir" => {
                if let Some(v) = args.get(i + 1) {
                    match a {
                        "--dir" => o.dir = Some(v.clone()),
                        "--desktop-dir" => o.desktop_dir = Some(v.clone()),
                        _ => o.start_dir = Some(v.clone()),
                    }
                    i += 1;
                }
            }
            _ if a.starts_with("--dir=") => o.dir = Some(a["--dir=".len()..].to_string()),
            _ if a.starts_with("--desktop-dir=") => {
                o.desktop_dir = Some(a["--desktop-dir=".len()..].to_string())
            }
            _ if a.starts_with("--start-dir=") => {
                o.start_dir = Some(a["--start-dir=".len()..].to_string())
            }
            _ => {}
        }
        i += 1;
    }
    o
}

// ---------- 小工具 ----------
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn default_install_dir() -> PathBuf {
    if let Ok(lad) = std::env::var("LOCALAPPDATA") {
        if !lad.trim().is_empty() {
            return PathBuf::from(lad).join("Programs").join("RD-EverSearch");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("RD-EverSearch")))
        .unwrap_or_else(|| PathBuf::from("RD-EverSearch"))
}

fn known_folder(csidl: i32) -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let hr = unsafe { SHGetFolderPathW(0, csidl, 0, 0, buf.as_mut_ptr()) };
    if hr < 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if end == 0 {
        None
    } else {
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
    }
}

fn desktop_dir(opts: &Opts) -> Option<PathBuf> {
    opts.desktop_dir
        .clone()
        .map(PathBuf::from)
        .or_else(|| known_folder(CSIDL_DESKTOPDIRECTORY))
}

fn start_menu_dir(opts: &Opts) -> Option<PathBuf> {
    opts.start_dir
        .clone()
        .map(PathBuf::from)
        .or_else(|| known_folder(CSIDL_PROGRAMS))
}

// ---------- 快捷方式（IShellLinkW + IPersistFile，纯 COM FFI） ----------
unsafe fn create_shortcut(lnk: &Path, target: &Path, workdir: &Path) -> Result<(), String> {
    let _hr_init = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
    let mut link: *mut c_void = std::ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_SHELLLINK,
        std::ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ISHELLLINKW,
        &mut link,
    );
    if hr < 0 || link.is_null() {
        return Err(format!("创建快捷方式组件失败（0x{:08X}）", hr as u32));
    }
    let vt = *(link as *const *const *const c_void);

    let set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
        std::mem::transmute(*vt.add(20));
    let set_desc: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
        std::mem::transmute(*vt.add(7));
    let set_workdir: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
        std::mem::transmute(*vt.add(9));
    let set_icon: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32 =
        std::mem::transmute(*vt.add(17));
    let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vt.add(2));

    let t = wide(&target.display().to_string());
    let d = wide(DISPLAY_NAME);
    let w = wide(&workdir.display().to_string());
    let _ = set_path(link, t.as_ptr());
    let _ = set_desc(link, d.as_ptr());
    let _ = set_workdir(link, w.as_ptr());
    let _ = set_icon(link, t.as_ptr(), 0);

    let mut pf: *mut c_void = std::ptr::null_mut();
    let qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32 =
        std::mem::transmute(*vt.add(0));
    let hr = qi(link, &IID_IPERSISTFILE, &mut pf);
    let mut result = Ok(());
    if hr < 0 || pf.is_null() {
        result = Err(format!("创建快捷方式失败（0x{:08X}）", hr as u32));
    } else {
        let pvt = *(pf as *const *const *const c_void);
        let save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32 =
            std::mem::transmute(*pvt.add(6));
        let l = wide(&lnk.display().to_string());
        let hr = save(pf, l.as_ptr(), 1);
        if hr < 0 {
            result = Err(format!("写入快捷方式失败（0x{:08X}）", hr as u32));
        }
        let rel: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*pvt.add(2));
        rel(pf);
    }
    release(link);
    result
}

// ---------- 卸载登记（HKCU，当前用户，无需管理员） ----------
unsafe fn reg_set_sz(hkey: isize, name: &str, val: &str) -> Result<(), String> {
    let n = wide(name);
    let v: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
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

unsafe fn reg_set_dword(hkey: isize, name: &str, val: u32) -> bool {
    let n = wide(name);
    let v = val.to_le_bytes();
    RegSetValueExW(hkey, n.as_ptr(), 0, REG_DWORD, v.as_ptr(), 4) == 0
}

fn write_registry(dir: &Path) -> Result<(), String> {
    unsafe {
        let mut hkey: isize = 0;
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
            return Err(format!("打开卸载登记项失败（错误码 {}）", rc));
        }
        let d = dir.display().to_string();
        let icon = format!("{}\\RD-EverSearch.exe,0", d);
        let uninst = format!("\"{}\\uninstall.exe\"", d);
        let mut res = Ok(());
        let pairs = [
            ("DisplayName", DISPLAY_NAME.to_string()),
            ("DisplayVersion", VERSION.to_string()),
            ("Publisher", "maple".to_string()),
            ("InstallLocation", d.clone()),
            ("DisplayIcon", icon),
            ("UninstallString", uninst),
        ];
        for (k, v) in pairs {
            if let Err(e) = reg_set_sz(hkey, k, &v) {
                res = Err(e);
                break;
            }
        }
        if res.is_ok() {
            let _ = reg_set_dword(hkey, "NoModify", 1);
            let _ = reg_set_dword(hkey, "NoRepair", 1);
            let _ = reg_set_dword(hkey, "EstimatedSize", 1100);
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

// ---------- 启动 / 自删除 ----------
fn launch_exe(path: &Path, workdir: &Path) {
    unsafe {
        let op = wide("open");
        let f = wide(&path.display().to_string());
        let d = wide(&workdir.display().to_string());
        ShellExecuteW(0, op.as_ptr(), f.as_ptr(), std::ptr::null(), d.as_ptr(), SW_SHOWNORMAL);
    }
}

fn open_folder(dir: &Path) {
    unsafe {
        let op = wide("open");
        let f = wide(&dir.display().to_string());
        ShellExecuteW(0, op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

/// 卸载后清理自身：用临时批处理延迟删除安装目录里的 RD-EverSearch.exe / uninstall.exe / 空目录
fn schedule_self_delete(dir: &Path) {
    let bat = std::env::temp_dir().join("RD-EverSearch_uninstall_cleanup.bat");
    let d = dir.display().to_string();
    let content = format!(
        "@echo off\r\nping 127.0.0.1 -n 2 >nul\r\ndel /f /q \"{d}\\RD-EverSearch.exe\" >nul 2>nul\r\ndel /f /q \"{d}\\uninstall.exe\" >nul 2>nul\r\nrmdir \"{d}\" >nul 2>nul\r\ndel /f /q \"%~f0\" >nul 2>nul\r\n"
    );
    if fs::write(&bat, content).is_ok() {
        let params = format!("/C \"\"{}\"\"", bat.display());
        unsafe {
            let op = wide("open");
            let cmd = wide("cmd.exe");
            let p = wide(&params);
            ShellExecuteW(0, op.as_ptr(), cmd.as_ptr(), p.as_ptr(), std::ptr::null(), SW_HIDE);
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

// ---------- 安装 / 卸载核心流程 ----------
fn do_install(dir: &Path, opts: &Opts) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("无法创建安装目录 {}：{}", dir.display(), e))?;
    let exe = dir.join("RD-EverSearch.exe");
    fs::write(&exe, APP_EXE).map_err(|e| format!("无法写入 {}：{}", exe.display(), e))?;

    // 把安装程序自身复制一份成卸载程序（若正在从该目录里的 uninstall.exe 运行则跳过）
    let uninst = dir.join("uninstall.exe");
    let cur = std::env::current_exe().map_err(|e| format!("无法定位安装程序自身：{}", e))?;
    if !same_file(&cur, &uninst) {
        fs::copy(&cur, &uninst).map_err(|e| format!("无法写入 {}：{}", uninst.display(), e))?;
    }

    if !opts.no_shortcuts {
        if let Some(desk) = desktop_dir(opts) {
            let _ = fs::create_dir_all(&desk);
            if let Err(e) = unsafe { create_shortcut(&desk.join("RD-EverSearch.lnk"), &exe, dir) } {
                return Err(e);
            }
        }
        if let Some(sm) = start_menu_dir(opts) {
            let _ = fs::create_dir_all(&sm);
            if let Err(e) = unsafe { create_shortcut(&sm.join("RD-EverSearch.lnk"), &exe, dir) } {
                return Err(e);
            }
        }
    }
    if !opts.no_registry {
        write_registry(dir)?;
    }
    if !opts.no_launch {
        launch_exe(&exe, dir);
    }
    Ok(())
}

fn do_uninstall(dir: &Path, opts: &Opts, defer_self: bool) -> Result<(), String> {
    if !opts.no_shortcuts {
        if let Some(desk) = desktop_dir(opts) {
            let _ = fs::remove_file(desk.join("RD-EverSearch.lnk"));
        }
        if let Some(sm) = start_menu_dir(opts) {
            let _ = fs::remove_file(sm.join("RD-EverSearch.lnk"));
        }
    }
    if !opts.no_registry {
        remove_registry();
    }
    let cur = std::env::current_exe().ok();
    let uninst = dir.join("uninstall.exe");
    let running_uninst = match &cur {
        Some(c) => same_file(c, &uninst),
        None => false,
    };
    if defer_self && running_uninst {
        schedule_self_delete(dir);
        return Ok(());
    }
    let _ = fs::remove_file(dir.join("RD-EverSearch.exe"));
    if !running_uninst {
        let _ = fs::remove_file(&uninst);
    }
    let _ = fs::remove_dir(dir);
    Ok(())
}

// ---------- 入口 ----------
fn main() {
    let raw: Vec<String> = std::env::args().collect();
    let opts = parse_opts(&raw[1..]);
    let stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();
    let uninstall_mode = opts.uninstall || stem == "uninstall";
    // 运行安装目录里的 uninstall.exe 时，以它自己所在的目录为卸载目标（不依赖默认路径）
    let dir = if let Some(d) = opts.dir.clone() {
        PathBuf::from(d)
    } else if uninstall_mode && stem == "uninstall" {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .unwrap_or_else(default_install_dir)
    } else {
        default_install_dir()
    };

    if opts.silent {
        let res = if uninstall_mode {
            let cur = std::env::current_exe().ok();
            let uninst = dir.join("uninstall.exe");
            let running_uninst = cur.map(|c| same_file(&c, &uninst)).unwrap_or(false);
            do_uninstall(&dir, &opts, false).map(|_| {
                if running_uninst {
                    schedule_self_delete(&dir);
                }
            })
        } else {
            do_install(&dir, &opts)
        };
        match res {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }

    if let Err(e) = run_gui(uninstall_mode, dir, opts) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

// ============================ 图形界面 ============================
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Install,
    Uninstall,
}
#[derive(Clone, Copy, PartialEq)]
enum State {
    Form,
    Done,
}

struct Fonts {
    brand: HFONT,
    title: HFONT,
    body: HFONT,
    strong: HFONT,
    label: HFONT,
    button: HFONT,
    hint: HFONT,
}

struct Setup {
    hwnd: HWND,
    mode: Mode,
    state: State,
    dir: PathBuf,
    opts: Opts,
    chk_desktop: bool,
    chk_startmenu: bool,
    err: Option<String>,
    hover: i32,
    pending_cleanup: bool,
    scale: i32,
    width: i32,
    height: i32,
    fonts: Fonts,
    br_bg: HBRUSH,
    br_panel: HBRUSH,
    br_ink: HBRUSH,
    br_accent: HBRUSH,
    br_accent_dark: HBRUSH,
    br_panel_hover: HBRUSH,
    pen_null: HPEN,
    pen_hair: HPEN,
    pen_paper: HPEN,
}

unsafe fn mk_font(face: &str, px: i32, weight: i32) -> HFONT {
    let f = wide(face);
    CreateFontW(-px.max(1), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, f.as_ptr())
}

fn run_gui(uninstall_mode: bool, dir: PathBuf, opts: Opts) -> Result<(), String> {
    unsafe {
        SetProcessDPIAware();
        let dpi = {
            let screen = GetDC(0);
            let d = if screen != 0 { GetDeviceCaps(screen, LOGPIXELSX) } else { 96 };
            if screen != 0 {
                ReleaseDC(0, screen);
            }
            if d <= 0 {
                96
            } else {
                d
            }
        };
        let scale = (dpi * 100 + 48) / 96;
        let sc = |v: i32| (v * scale + 50) / 100;
        let (cw, ch) = (sc(WIN_W), sc(WIN_H));
        // CreateWindowEx 的宽高含标题栏与边框：换算成外框尺寸，保证客户区正好是设计尺寸
        let style = WS_CAPTION | WS_SYSMENU | WS_VISIBLE;
        let mut adj = RECT { left: 0, top: 0, right: cw, bottom: ch };
        AdjustWindowRectEx(&mut adj, style, 0, 0);
        let (ww, wh) = (adj.right - adj.left, adj.bottom - adj.top);

        let hinstance = GetModuleHandleW(std::ptr::null());
        let cursor = LoadCursorW(0, 32512 as *const u16);
        let icon = LoadIconW(0, 32512 as *const u16);
        let cls = wide("RDEverSearchSetupWindowClass");
        let bg = CreateSolidBrush(C_BG);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wndproc as *const () as usize,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon,
            hCursor: cursor,
            hbrBackground: bg,
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: icon,
        };
        if RegisterClassExW(&wc) == 0 {
            return Err("注册窗口类失败".to_string());
        }
        let title = wide(if uninstall_mode {
            "卸载 RD-EverSearch — 轻量文件搜索"
        } else {
            "安装 RD-EverSearch — 轻量文件搜索"
        });
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            style,
            0x8000_0000u32 as i32,
            0x8000_0000u32 as i32,
            ww,
            wh,
            0,
            0,
            hinstance,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            return Err("创建安装窗口失败".to_string());
        }
        // 按实际窗口尺寸居中到工作区
        let mut wr: RECT = zeroed();
        GetWindowRect(hwnd, &mut wr);
        let mut work: RECT = zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut c_void, 0) != 0 {
            let ww2 = wr.right - wr.left;
            let wh2 = wr.bottom - wr.top;
            let x = work.left + ((work.right - work.left - ww2) / 2).max(0);
            let y = work.top + ((work.bottom - work.top - wh2) / 2).max(0);
            MoveWindow(hwnd, x, y, ww2, wh2, 0);
        }

        let fonts = Fonts {
            brand: mk_font(FACE_DISPLAY, sc(22), 700),
            title: mk_font(FACE_DISPLAY, sc(27), 700),
            body: mk_font(FACE_TEXT, sc(14), 400),
            strong: mk_font(FACE_TEXT, sc(14), 600),
            label: mk_font(FACE_TEXT, sc(12), 400),
            button: mk_font(FACE_TEXT, sc(15), 700),
            hint: mk_font(FACE_TEXT, sc(12), 400),
        };

        let app = Box::new(Setup {
            hwnd,
            mode: if uninstall_mode { Mode::Uninstall } else { Mode::Install },
            state: State::Form,
            dir,
            opts,
            chk_desktop: true,
            chk_startmenu: true,
            err: None,
            hover: 0,
            pending_cleanup: false,
            scale,
            width: 0,
            height: 0,
            fonts,
            br_bg: CreateSolidBrush(C_BG),
            br_panel: CreateSolidBrush(C_PANEL),
            br_panel_hover: CreateSolidBrush(C_PANEL_HOVER),
            br_ink: CreateSolidBrush(C_INK),
            br_accent: CreateSolidBrush(C_ACCENT),
            br_accent_dark: CreateSolidBrush(C_ACCENT_DARK),
            pen_null: CreatePen(PS_NULL, 0, 0),
            pen_hair: CreatePen(PS_SOLID, sc(1).max(1), C_HAIR),
            pen_paper: CreatePen(PS_SOLID, sc(2).max(1), C_CARD),
        });
        let ptr = Box::into_raw(app);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        let a = &mut *ptr;
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        a.width = rc.right - rc.left;
        a.height = rc.bottom - rc.top;

        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DeleteObject(bg);
        Ok(())
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Setup;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    match msg {
        WM_PAINT => {
            app.on_paint();
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hv = app.hit(x, y);
            if hv != app.hover {
                app.hover = hv;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            app.click(x, y);
            0
        }
        WM_KEYDOWN => {
            let vk = wparam as i32;
            if vk == VK_RETURN {
                app.primary_action();
            } else if vk == VK_ESCAPE {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            if app.pending_cleanup {
                schedule_self_delete(&app.dir);
            }
            app.cleanup();
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl Setup {
    fn sc(&self, v: i32) -> i32 {
        (v * self.scale + 50) / 100
    }

    fn cleanup(&mut self) {
        unsafe {
            for h in [
                self.fonts.brand,
                self.fonts.title,
                self.fonts.body,
                self.fonts.strong,
                self.fonts.label,
                self.fonts.button,
                self.fonts.hint,
            ] {
                DeleteObject(h);
            }
            for b in [
                self.br_bg,
                self.br_panel,
                self.br_panel_hover,
                self.br_ink,
                self.br_accent,
                self.br_accent_dark,
                self.pen_null,
                self.pen_hair,
                self.pen_paper,
            ] {
                DeleteObject(b);
            }
        }
    }

    fn primary_rect(&self) -> RECT {
        let bx = self.width - self.sc(PAD) - self.sc(BTN_W);
        let by = self.height - self.sc(PAD) - self.sc(BTN_H) - self.sc(8);
        RECT {
            left: bx,
            top: by,
            right: bx + self.sc(BTN_W),
            bottom: by + self.sc(BTN_H),
        }
    }

    fn secondary_rect(&self) -> RECT {
        let p = self.primary_rect();
        let w = self.sc(BTN2_W);
        RECT {
            left: p.left - self.sc(8) - w,
            top: p.top,
            right: p.left - self.sc(8),
            bottom: p.bottom,
        }
    }

    fn chk_rects(&self) -> (RECT, RECT) {
        let s = self.sc(CHK_SIZE);
        let x = self.sc(PAD);
        let y1 = self.sc(260);
        let y2 = self.sc(291);
        (
            RECT { left: x, top: y1, right: x + s, bottom: y1 + s },
            RECT { left: x, top: y2, right: x + s, bottom: y2 + s },
        )
    }

    fn hit(&self, x: i32, y: i32) -> i32 {
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if inside(&self.primary_rect()) {
            return 1;
        }
        if self.state == State::Form && inside(&self.secondary_rect()) {
            return 2;
        }
        if self.mode == Mode::Install && self.state == State::Form {
            let (a, b) = self.chk_rects();
            let pad = self.sc(10);
            let wide_a = RECT { left: a.left, top: a.top - pad, right: a.left + self.sc(240), bottom: a.bottom + pad };
            let wide_b = RECT { left: b.left, top: b.top - pad, right: b.left + self.sc(240), bottom: b.bottom + pad };
            if inside(&wide_a) {
                return 3;
            }
            if inside(&wide_b) {
                return 4;
            }
        }
        0
    }

    fn click(&mut self, x: i32, y: i32) {
        match self.hit(x, y) {
            1 => self.primary_action(),
            2 => unsafe {
                DestroyWindow(self.hwnd);
            },
            3 => {
                self.chk_desktop = !self.chk_desktop;
                unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
            }
            4 => {
                self.chk_startmenu = !self.chk_startmenu;
                unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
            }
            _ => {}
        }
    }

    fn primary_action(&mut self) {
        if self.state == State::Done {
            unsafe {
                DestroyWindow(self.hwnd);
            }
            return;
        }
        match self.mode {
            Mode::Install => {
                // 向导界面里的复选框决定是否创建快捷方式
                let res = do_install_custom(&self.dir, &self.opts, self.chk_desktop, self.chk_startmenu);
                match res {
                    Ok(()) => {
                        self.err = None;
                        self.state = State::Done;
                    }
                    Err(e) => self.err = Some(e),
                }
            }
            Mode::Uninstall => {
                let uninst = self.dir.join("uninstall.exe");
                let running_uninst = std::env::current_exe()
                    .ok()
                    .map(|c| same_file(&c, &uninst))
                    .unwrap_or(false);
                match do_uninstall(&self.dir, &self.opts, false) {
                    Ok(()) => {
                        self.err = None;
                        self.state = State::Done;
                        // 若本程序就是安装目录里的 uninstall.exe，退出时用临时批处理清理残留
                        self.pending_cleanup = running_uninst;
                    }
                    Err(e) => self.err = Some(e),
                }
            }
        }
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    // ---------- 绘制 ----------
    unsafe fn on_paint(&self) {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(self.hwnd, &mut ps);
        let (w, h) = (self.width, self.height);
        if w > 0 && h > 0 {
            let mdc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(mdc, bmp);
            self.draw(mdc);
            BitBlt(hdc, 0, 0, w, h, mdc, 0, 0, SRCCOPY);
            SelectObject(mdc, old);
            DeleteObject(bmp);
            DeleteDC(mdc);
        }
        EndPaint(self.hwnd, &ps);
    }

    unsafe fn fill(&self, hdc: HDC, x: i32, y: i32, w: i32, h: i32, br: HBRUSH) {
        let rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
        FillRect(hdc, &rc, br);
    }

    unsafe fn round_fill(&self, hdc: HDC, rc: RECT, radius: i32, br: HBRUSH) {
        let old_pen = SelectObject(hdc, self.pen_null);
        let old_br = SelectObject(hdc, br);
        RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius * 2, radius * 2);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_br);
    }

    unsafe fn round_outline(&self, hdc: HDC, rc: RECT, radius: i32, br: HBRUSH, pen: HPEN) {
        let old_pen = SelectObject(hdc, pen);
        let old_br = SelectObject(hdc, br);
        RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius * 2, radius * 2);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_br);
    }

    unsafe fn draw(&self, hdc: HDC) {
        let w = self.width;
        let h = self.height;
        let pad = self.sc(PAD);
        SetBkMode(hdc, TRANSPARENT);
        self.fill(hdc, 0, 0, w, h, self.br_bg);

        // 顶部字标 + 版本文案
        SelectObject(hdc, self.fonts.brand);
        SetTextColor(hdc, C_INK);
        let mut rc_b = RECT { left: pad, top: self.sc(24), right: pad + self.sc(260), bottom: self.sc(24) + self.sc(30) };
        draw_text(hdc, "RD-EverSearch", &mut rc_b, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        SelectObject(hdc, self.fonts.hint);
        SetTextColor(hdc, C_MUTED);
        let tag = format!("图形界面版 {} · Windows x64", VERSION);
        let mut rc_v = RECT {
            left: w - pad - self.sc(260),
            top: self.sc(29),
            right: w - pad,
            bottom: self.sc(29) + self.sc(20),
        };
        draw_text(hdc, &tag, &mut rc_v, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // 标题
        let title = match (self.mode, self.state) {
            (Mode::Install, State::Form) => "安装 RD-EverSearch 到这台电脑",
            (Mode::Install, State::Done) => "安装完成",
            (Mode::Uninstall, State::Form) => "卸载 RD-EverSearch",
            (Mode::Uninstall, State::Done) => "已卸载",
        };
        SelectObject(hdc, self.fonts.title);
        SetTextColor(hdc, C_INK);
        let mut rc_t = RECT { left: pad, top: self.sc(68), right: w - pad, bottom: self.sc(68) + self.sc(42) };
        draw_text(hdc, title, &mut rc_t, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // 说明段落
        let sub = match (self.mode, self.state) {
            (Mode::Install, State::Form) => {
                "RD-EverSearch：Rust × 豆包打造的轻量文件搜索，双击即用，按盘分列展示。\n查询毫秒级返回；无需管理员权限，索引只保存在本机，不联网也不上传数据。"
            }
            (Mode::Install, State::Done) => {
                "RD-EverSearch 已安装到下面的位置并创建了快捷方式，现在可以直接打开使用。"
            }
            (Mode::Uninstall, State::Form) => {
                "将移除 RD-EverSearch 程序、桌面和开始菜单快捷方式以及卸载登记。\n搜索索引缓存会保留，以后重新安装仍可直接使用。"
            }
            (Mode::Uninstall, State::Done) => "RD-EverSearch 已从这台电脑移除，感谢使用。",
        };
        SelectObject(hdc, self.fonts.body);
        SetTextColor(hdc, C_MUTED);
        let mut rc_s = RECT {
            left: pad,
            top: self.sc(118),
            right: w - pad,
            bottom: self.sc(118) + self.sc(66),
        };
        draw_text(hdc, sub, &mut rc_s, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);

        // 位置面板
        let py = self.sc(196);
        let ph = self.sc(56);
        let panel = RECT { left: pad, top: py, right: w - pad, bottom: py + ph };
        self.round_outline(hdc, panel, self.sc(12), self.br_panel, self.pen_hair);
        SelectObject(hdc, self.fonts.label);
        SetTextColor(hdc, C_MUTED);
        let cap = if self.mode == Mode::Install { "安装位置" } else { "卸载位置" };
        let mut rc_l = RECT { left: pad + self.sc(16), top: py + self.sc(8), right: w - pad - self.sc(16), bottom: py + self.sc(8) + self.sc(18) };
        draw_text(hdc, cap, &mut rc_l, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(hdc, self.fonts.strong);
        SetTextColor(hdc, C_INK);
        let path = self.dir.display().to_string();
        let mut rc_p = RECT {
            left: pad + self.sc(16),
            top: py + self.sc(26),
            right: w - pad - self.sc(16),
            bottom: py + self.sc(26) + self.sc(22),
        };
        draw_text(hdc, &path, &mut rc_p, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);

        // 复选框（仅安装向导）
        if self.mode == Mode::Install && self.state == State::Form {
            let (a, b) = self.chk_rects();
            self.draw_check(hdc, a, self.chk_desktop, self.hover == 3, "创建桌面快捷方式");
            self.draw_check(hdc, b, self.chk_startmenu, self.hover == 4, "创建开始菜单快捷方式");
        }

        // 错误提示
        if let Some(e) = &self.err {
            SelectObject(hdc, self.fonts.label);
            SetTextColor(hdc, C_ACCENT);
            let mut rc_e = RECT { left: pad, top: self.sc(336), right: w - pad, bottom: self.sc(336) + self.sc(22) };
            draw_text(hdc, e, &mut rc_e, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }

        // 底部按钮
        let pr = self.primary_rect();
        let primary_label = match (self.mode, self.state) {
            (Mode::Install, State::Form) => "安装",
            (Mode::Uninstall, State::Form) => "卸载",
            _ => "完成",
        };
        let pbrush = if self.hover == 1 {
            self.br_accent_dark
        } else if self.state == State::Form && self.mode == Mode::Uninstall {
            self.br_accent
        } else {
            self.br_ink
        };
        self.round_fill(hdc, pr, self.sc(12), pbrush);
        SelectObject(hdc, self.fonts.button);
        SetTextColor(hdc, C_CARD);
        let mut rc_pt = RECT { left: pr.left, top: pr.top, right: pr.right, bottom: pr.bottom };
        draw_text(hdc, primary_label, &mut rc_pt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        if self.state == State::Form {
            let sr = self.secondary_rect();
            SetTextColor(hdc, if self.hover == 2 { C_INK } else { C_MUTED });
            let mut rc_st = RECT { left: sr.left, top: sr.top, right: sr.right, bottom: sr.bottom };
            draw_text(hdc, "取消", &mut rc_st, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }

        // 左下角一行小字
        SelectObject(hdc, self.fonts.hint);
        SetTextColor(hdc, C_MUTED);
        let foot = match (self.mode, self.state) {
            (Mode::Install, State::Form) => "安装到当前用户目录 · 无需管理员权限",
            (Mode::Install, State::Done) => "之后从桌面或开始菜单里的 RD-EverSearch 打开即可使用",
            (Mode::Uninstall, State::Form) => "仅移除本程序 · 不会删除搜索缓存",
            (Mode::Uninstall, State::Done) => "搜索索引缓存已保留 · 重新安装可继续使用",
        };
        let mut rc_f = RECT {
            left: pad,
            top: pr.top,
            right: pr.left - self.sc(16),
            bottom: pr.bottom,
        };
        draw_text(hdc, foot, &mut rc_f, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    }

    unsafe fn draw_check(&self, hdc: HDC, box_rc: RECT, checked: bool, hot: bool, label: &str) {
        if checked {
            // 勾选：墨色圆角方块 + 纸白对勾
            let br = if hot { self.br_accent } else { self.br_ink };
            self.round_fill(hdc, box_rc, self.sc(5), br);
            let old_pen = SelectObject(hdc, self.pen_paper);
            let x = box_rc.left;
            let y = box_rc.top;
            MoveToEx(hdc, x + self.sc(4), y + self.sc(9), std::ptr::null_mut());
            LineTo(hdc, x + self.sc(7), y + self.sc(12));
            LineTo(hdc, x + self.sc(14), y + self.sc(5));
            SelectObject(hdc, old_pen);
        } else {
            self.round_outline(hdc, box_rc, self.sc(5), self.br_bg, self.pen_hair);
        }
        SelectObject(hdc, self.fonts.body);
        SetTextColor(hdc, if hot { C_ACCENT } else { C_INK });
        let mut rc = RECT {
            left: box_rc.right + self.sc(10),
            top: box_rc.top - self.sc(4),
            right: self.width - self.sc(PAD),
            bottom: box_rc.bottom + self.sc(4),
        };
        draw_text(hdc, label, &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    }
}

/// 复选框只勾了其一时使用：逐项创建快捷方式（其余流程同 do_install）
fn do_install_custom(dir: &Path, opts: &Opts, desktop: bool, startmenu: bool) -> Result<(), String> {
    let mut o = opts.clone();
    o.no_shortcuts = true;
    o.no_launch = true;
    do_install(dir, &o)?;
    let exe = dir.join("RD-EverSearch.exe");
    if desktop {
        if let Some(d) = desktop_dir(opts) {
            let _ = fs::create_dir_all(&d);
            unsafe { create_shortcut(&d.join("RD-EverSearch.lnk"), &exe, dir)? };
        }
    }
    if startmenu {
        if let Some(d) = start_menu_dir(opts) {
            let _ = fs::create_dir_all(&d);
            unsafe { create_shortcut(&d.join("RD-EverSearch.lnk"), &exe, dir)? };
        }
    }
    if !opts.no_launch {
        launch_exe(&exe, dir);
    }
    Ok(())
}

unsafe fn text_w(hdc: HDC, s: &str) -> i32 {
    let w: Vec<u16> = s.encode_utf16().collect();
    if w.is_empty() {
        return 0;
    }
    let mut sz = SIZE::default();
    GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut sz);
    sz.cx
}

unsafe fn draw_text(hdc: HDC, s: &str, rc: &mut RECT, flags: u32) {
    let w: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(hdc, w.as_ptr(), w.len() as i32, rc, flags);
}