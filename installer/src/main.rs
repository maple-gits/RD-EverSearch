//! RD-EverSearch 图形界面版安装程序（v0.1.0，纯 Win32/GDI，零第三方依赖）
//!
//! 一个 exe 干两件事：
//! - 双击 = 安装向导：可自定义安装目录（默认 `%LOCALAPPDATA%\Programs\RD-EverSearch`），
//!   安装前自动检查旧版本并按情况询问是否更新/卸载，带安装过场动画、软件图标、
//!   桌面快捷方式与开始菜单快捷方式，写入当前用户的卸载登记，并启动 RD-EverSearch；
//! - 安装目录里的 `uninstall.exe`（就是本程序的副本）= 卸载向导：移除程序、快捷方式与登记，保留搜索缓存。
//!
//! 本安装程序只内嵌图形界面版 RD-EverSearch.exe，不包含任何命令行版本组件。
//! 内部参数（自动化测试用）：--silent --dir= --desktop-dir= --start-dir= --no-shortcuts
//!   --no-registry --no-launch --yes --uninstall
#![windows_subsystem = "windows"]
#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::time::Instant;

const APP_EXE: &[u8] = include_bytes!("../staging/RD-EverSearch.exe");
const APP_ICON_BYTES: &[u8] = include_bytes!("../../packaging/RD-EverSearch.ico");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DISPLAY_NAME: &str = "RD-EverSearch — 轻量文件搜索";
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RD-EverSearch";
const APP_EXE_NAME: &str = "RD-EverSearch.exe";
const UNINSTALL_EXE_NAME: &str = "uninstall.exe";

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
    fn LoadImageW(
        hInstance: HINSTANCE,
        name: *const u16,
        typ: u32,
        cx: i32,
        cy: i32,
        fuLoad: u32,
    ) -> HICON;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn SystemParametersInfoW(uiAction: u32, uiParam: u32, pvParam: *mut c_void, fWinIni: u32) -> i32;
    fn SetForegroundWindow(hWnd: HWND) -> i32;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn GetModuleHandleW(lpModuleName: *const u16) -> isize;
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: u32, lpTimerFunc: usize) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> i32;
    fn SendMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, cchMaxCount: i32) -> i32;
    fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> i32;
    fn SetFocus(hWnd: HWND) -> HWND;
    fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: u32,
        hbrFlickerFreeDraw: HBRUSH,
        diFlags: u32,
    ) -> i32;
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
    fn SetBkColor(hdc: HDC, color: u32) -> u32;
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
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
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
    fn SHBrowseForFolderW(lpbi: *const BROWSEINFOW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, pszPath: *mut u16) -> i32;
}

#[repr(C)]
struct BROWSEINFOW {
    hwndOwner: HWND,
    pidlRoot: *const c_void,
    pszDisplayName: *mut u16,
    lpszTitle: *const u16,
    ulFlags: u32,
    lpfn: isize,
    lParam: LPARAM,
    iImage: i32,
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
    fn RegOpenKeyExW(
        hKey: isize,
        lpSubKey: *const u16,
        ulOptions: u32,
        samDesired: u32,
        phkResult: *mut isize,
    ) -> i32;
    fn RegQueryValueExW(
        hKey: isize,
        lpValueName: *const u16,
        lpReserved: *mut u32,
        lpType: *mut u32,
        lpData: *mut u8,
        lpcbData: *mut u32,
    ) -> i32;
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
    fn CoTaskMemFree(pv: *mut c_void);
}

// ---------- 常量 ----------
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETFONT: u32 = 0x0030;
const WM_SETICON: u32 = 0x0080;
const WM_KEYDOWN: u32 = 0x0100;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_CTLCOLOREDIT: u32 = 0x0133;

const GWLP_USERDATA: i32 = -21;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const ES_AUTOHSCROLL: u32 = 0x0080;
const CS_VREDRAW: u32 = 0x1;
const CS_HREDRAW: u32 = 0x2;
const SW_SHOWNORMAL: i32 = 1;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;

const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const DI_NORMAL: u32 = 0x0003;

const MB_YESNO: u32 = 0x0000_0004;
const MB_ICONQUESTION: u32 = 0x0000_0020;
const MB_ICONWARNING: u32 = 0x0000_0030;
const IDYES: i32 = 6;

const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
const BIF_EDITBOX: u32 = 0x0010;
const BIF_NEWDIALOGSTYLE: u32 = 0x0040;

const KEY_READ: u32 = 0x0002_0019;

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
const WIN_W: i32 = 640;
const WIN_H: i32 = 480;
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
    yes: bool,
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
            "--yes" => o.yes = true,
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
        "@echo off\r\nping 127.0.0.1 -n 3 >nul\r\nfor /L %%i in (1,1,15) do (\r\n  del /f /q \"{d}\\RD-EverSearch.exe\" >nul 2>nul\r\n  del /f /q \"{d}\\uninstall.exe\" >nul 2>nul\r\n  rmdir \"{d}\" >nul 2>nul\r\n  if not exist \"{d}\" goto done\r\n  ping 127.0.0.1 -n 2 >nul\r\n)\r\n:done\r\ndel /f /q \"%~f0\" >nul 2>nul\r\n",
        d = d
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

// ---------- 安装路径 / 旧版本检测 / 询问 ----------
#[derive(Clone)]
struct OldInstall {
    dir: PathBuf,
    version: String,
}

fn path_key(p: &Path) -> String {
    let s = p.display().to_string().replace('/', "\\");
    s.trim_end_matches('\\').to_ascii_lowercase()
}

fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

/// 展开 %VAR% 形式的环境变量（找不到就保留原文）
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

fn validate_install_dir(raw: &str) -> Result<PathBuf, String> {
    let mut s = raw.trim().trim_matches('"').trim().to_string();
    if s.is_empty() {
        return Err("安装位置不能为空".to_string());
    }
    s = expand_env_vars(&s);
    if s.contains('<') || s.contains('>') || s.contains('|') || s.contains('?') || s.contains('*') {
        return Err("安装位置包含非法字符".to_string());
    }
    let p = PathBuf::from(&s);
    if !p.is_absolute() {
        return Err("请填写完整路径，例如 D:\\Apps\\RD-EverSearch".to_string());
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
        let mut hkey: isize = 0;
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

/// 检查所有可能的旧版本位置：当前目标、默认目录、卸载登记里记录的位置
fn detect_old_installs(target: &Path, default_dir: &Path) -> Vec<OldInstall> {
    let reg_dir = read_reg_sz("InstallLocation").map(PathBuf::from);
    let reg_ver = read_reg_sz("DisplayVersion").unwrap_or_else(|| "旧版本".to_string());
    let mut candidates: Vec<PathBuf> = vec![target.to_path_buf(), default_dir.to_path_buf()];
    if let Some(d) = &reg_dir {
        candidates.push(d.clone());
    }
    let mut out: Vec<OldInstall> = Vec::new();
    for c in candidates {
        if !c.is_dir() {
            continue;
        }
        let has_app = c.join(APP_EXE_NAME).is_file();
        let has_uninst = c.join(UNINSTALL_EXE_NAME).is_file();
        if !has_app && !has_uninst {
            continue;
        }
        if out.iter().any(|o| same_path(&o.dir, &c)) {
            continue;
        }
        let version = if reg_dir.as_ref().map(|d| same_path(d, &c)).unwrap_or(false) {
            reg_ver.clone()
        } else {
            "旧版本".to_string()
        };
        out.push(OldInstall { dir: c, version });
    }
    out
}

fn old_hint_text(target: &Path) -> String {
    let default_dir = default_install_dir();
    let olds = detect_old_installs(target, &default_dir);
    if olds.is_empty() {
        "未检测到旧版本 · 安装前仍会自动检查".to_string()
    } else if olds[0].version == "旧版本" {
        "检测到已安装的旧版本 · 安装前会询问是否更新或卸载".to_string()
    } else {
        format!(
            "检测到旧版本 {} · 安装前会询问是否更新或卸载",
            olds[0].version
        )
    }
}

fn ask_confirm(hwnd: HWND, text: &str, title: &str, warning: bool) -> bool {
    let t = wide(text);
    let c = wide(title);
    let flags = MB_YESNO | if warning { MB_ICONWARNING } else { MB_ICONQUESTION };
    unsafe { MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), flags) == IDYES }
}

/// 安装前统一检查旧版本并询问用户：
/// - 默认位置已有旧版：询问是否覆盖更新，不同意则取消安装；
/// - 自定义位置（或旧版在别处）：询问是否先卸载旧版本，不同意则无法继续安装。
fn resolve_old_before_install(hwnd: HWND, target: &Path, opts: &Opts) -> Result<(), String> {
    let default_dir = default_install_dir();
    let olds = detect_old_installs(target, &default_dir);
    if olds.is_empty() {
        return Ok(());
    }
    let is_default = same_path(target, &default_dir);
    let old_at_target = olds.iter().find(|o| same_path(&o.dir, target)).cloned();
    let all_desc = olds
        .iter()
        .map(|o| format!("{}（{}）", o.dir.display(), o.version))
        .collect::<Vec<_>>()
        .join("\n");

    if is_default && old_at_target.is_some() {
        let old = old_at_target.unwrap();
        let msg = format!(
            "检测到已安装旧版本 RD-EverSearch {}\n位置：{}\n\n是否更新并覆盖安装到默认位置？\n选择“否”将取消安装。",
            old.version,
            old.dir.display()
        );
        let accepted = if opts.silent {
            if !opts.yes {
                return Err(format!(
                    "检测到旧版本 RD-EverSearch {}（{}）；非交互模式需加 --yes 确认更新后重试",
                    old.version,
                    old.dir.display()
                ));
            }
            true
        } else {
            ask_confirm(hwnd, &msg, "检测到旧版本 — RD-EverSearch", false)
        };
        if !accepted {
            return Err("已取消：未同意更新旧版本，安装未进行。".to_string());
        }
        // 若卸载登记还指向其他旧目录，同样先把残留旧版清理掉，避免出现两份安装
        for o in &olds {
            if !same_path(&o.dir, target) {
                do_uninstall(&o.dir, opts, false)?;
            }
        }
        Ok(())
    } else {
        let msg = format!(
            "检测到已安装旧版本 RD-EverSearch：\n{}\n\n是否先卸载旧版本，再继续安装到：\n{}\n\n选择“否”将无法继续安装。",
            all_desc,
            target.display()
        );
        let accepted = if opts.silent {
            if !opts.yes {
                return Err(format!(
                    "检测到旧版本 RD-EverSearch：{}；非交互模式需加 --yes 确认卸载后重试",
                    all_desc.replace('\n', "；")
                ));
            }
            true
        } else {
            ask_confirm(hwnd, &msg, "卸载旧版本 — RD-EverSearch", true)
        };
        if !accepted {
            return Err("已取消：未卸载旧版本，无法继续安装。".to_string());
        }
        for o in &olds {
            do_uninstall(&o.dir, opts, false)?;
        }
        Ok(())
    }
}

fn pick_folder(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let title = wide("选择 RD-EverSearch 的安装文件夹");
        let mut display = [0u16; 260];
        let bi = BROWSEINFOW {
            hwndOwner: hwnd,
            pidlRoot: std::ptr::null(),
            pszDisplayName: display.as_mut_ptr(),
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_EDITBOX | BIF_NEWDIALOGSTYLE,
            lpfn: 0,
            lParam: 0,
            iImage: 0,
        };
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr());
        CoTaskMemFree(pidl);
        if ok == 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if end == 0 {
            None
        } else {
            Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
        }
    }
}

unsafe fn load_app_icon(hinstance: HINSTANCE) -> HICON {
    // 优先加载 256px 的 PNG 图标条目，界面按 56px 等尺寸缩放时保持清晰
    let mut icon = LoadImageW(hinstance, 1 as *const u16, 1, 256, 256, 0);
    if icon == 0 {
        icon = LoadIconW(hinstance, 1 as *const u16);
    }
    if icon == 0 {
        // 兜底：从内嵌 ICO 里取 48x48 的 DIB 条目创建 HICON
        let d = APP_ICON_BYTES;
        if d.len() > 6 {
            let count = u16::from_le_bytes([d[4], d[5]]) as usize;
            for i in 0..count {
                let off = 6 + i * 16;
                if off + 16 > d.len() {
                    break;
                }
                let w = if d[off] == 0 { 256 } else { d[off] as usize };
                let size = u32::from_le_bytes([d[off + 8], d[off + 9], d[off + 10], d[off + 11]]) as usize;
                let img_off = u32::from_le_bytes([d[off + 12], d[off + 13], d[off + 14], d[off + 15]]) as usize;
                if w == 48 && img_off + size <= d.len() {
                    icon = CreateIconFromResourceEx(
                        d[img_off..].as_ptr(),
                        size as u32,
                        1,
                        0x0003_0000,
                        48,
                        48,
                        0,
                    );
                    if icon != 0 {
                        break;
                    }
                }
            }
        }
    }
    if icon == 0 {
        icon = LoadIconW(0, 32512 as *const u16);
    }
    icon
}

#[link(name = "user32")]
extern "system" {
    fn CreateIconFromResourceEx(
        presbits: *const u8,
        dwResSize: u32,
        fIcon: i32,
        dwVer: u32,
        cxDesired: i32,
        cyDesired: i32,
        flags: u32,
    ) -> HICON;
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
    let exe = dir.join(APP_EXE_NAME);
    if exe.is_file() {
        fs::remove_file(&exe).map_err(|e| {
            format!(
                "无法删除旧版本程序 {}：{}（旧版本可能正在运行，请先关闭后重试）",
                exe.display(),
                e
            )
        })?;
    }
    if !running_uninst {
        let u = dir.join(UNINSTALL_EXE_NAME);
        if u.is_file() {
            if let Err(e) = fs::remove_file(&u) {
                if defer_self {
                    schedule_self_delete(dir);
                    return Ok(());
                }
                return Err(format!("无法删除 {}：{}", u.display(), e));
            }
        }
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
        if uninstall_mode {
            PathBuf::from(d)
        } else {
            match validate_install_dir(&d) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(2);
                }
            }
        }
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
            let uninst = dir.join(UNINSTALL_EXE_NAME);
            let running_uninst = cur.map(|c| same_file(&c, &uninst)).unwrap_or(false);
            do_uninstall(&dir, &opts, false).map(|_| {
                if running_uninst {
                    schedule_self_delete(&dir);
                }
            })
        } else {
            resolve_old_before_install(0, &dir, &opts).and_then(|_| do_install(&dir, &opts))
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
    Installing,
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
    br_accent_soft: HBRUSH,
    br_panel_hover: HBRUSH,
    pen_null: HPEN,
    pen_hair: HPEN,
    pen_paper: HPEN,
    h_edit: HWND,
    h_icon: HICON,
    old_hint: String,
    install_start: Instant,
    install_done: bool,
    install_error: Option<String>,
    timer_on: bool,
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
        let icon = load_app_icon(hinstance);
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

        let old_hint = if uninstall_mode {
            String::new()
        } else {
            old_hint_text(&dir)
        };
        let app = Box::new(Setup {
            hwnd,
            mode: if uninstall_mode { Mode::Uninstall } else { Mode::Install },
            state: State::Form,
            dir: dir.clone(),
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
            br_accent_soft: CreateSolidBrush(rgb(255, 228, 219)),
            pen_null: CreatePen(PS_NULL, 0, 0),
            pen_hair: CreatePen(PS_SOLID, sc(1).max(1), C_HAIR),
            pen_paper: CreatePen(PS_SOLID, sc(2).max(1), C_CARD),
            h_edit: 0,
            h_icon: icon,
            old_hint,
            install_start: Instant::now(),
            install_done: false,
            install_error: None,
            timer_on: false,
        });
        let ptr = Box::into_raw(app);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        let a = &mut *ptr;
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        a.width = rc.right - rc.left;
        a.height = rc.bottom - rc.top;

        // 安装模式：真实 EDIT 控件用于输入 / 修改自定义安装路径
        if !uninstall_mode {
            let er = a.edit_rect();
            let edit_cls = wide("EDIT");
            let cur_text = wide(&a.dir.display().to_string());
            let h_edit = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                cur_text.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
                er.left,
                er.top,
                er.right - er.left,
                er.bottom - er.top,
                hwnd,
                101,
                hinstance,
                std::ptr::null_mut(),
            );
            if h_edit != 0 {
                SendMessageW(h_edit, WM_SETFONT, a.fonts.body as WPARAM, 1);
                // EM_SETMARGINS = 0x00D3，左右各留 6px 内边距
                SendMessageW(h_edit, 0x00D3, 3, (sc(6) | (sc(6) << 16)) as LPARAM);
                a.h_edit = h_edit;
            }
        }
        SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon as LPARAM);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon as LPARAM);

        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        if a.h_edit != 0 {
            SetFocus(a.h_edit);
        }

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
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetBkColor(hdc, C_CARD);
            SetTextColor(hdc, C_INK);
            app.br_panel as LRESULT
        }
        WM_TIMER => {
            if wparam == 1 {
                app.on_timer();
            }
            0
        }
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
            } else if vk == VK_ESCAPE && app.state == State::Form {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            if app.timer_on {
                KillTimer(hwnd, 1);
            }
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
                self.br_accent_soft,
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

    fn location_panel(&self) -> RECT {
        let pad = self.sc(PAD);
        let py = self.sc(178);
        RECT { left: pad, top: py, right: self.width - pad, bottom: py + self.sc(68) }
    }

    fn edit_rect(&self) -> RECT {
        let p = self.location_panel();
        let left = p.left + self.sc(14);
        let top = p.top + self.sc(31);
        let right = self.browse_rect().left - self.sc(10);
        RECT { left, top, right, bottom: top + self.sc(26) }
    }

    fn browse_rect(&self) -> RECT {
        let p = self.location_panel();
        let w = self.sc(84);
        let h = self.sc(26);
        let right = p.right - self.sc(12);
        let top = p.top + self.sc(32);
        RECT { left: right - w, top, right, bottom: top + h }
    }

    fn chk_rects(&self) -> (RECT, RECT) {
        let s = self.sc(CHK_SIZE);
        let x = self.sc(PAD);
        let y1 = self.sc(284);
        let y2 = self.sc(316);
        (
            RECT { left: x, top: y1, right: x + s, bottom: y1 + s },
            RECT { left: x, top: y2, right: x + s, bottom: y2 + s },
        )
    }

    fn current_dir_text(&self) -> String {
        if self.mode == Mode::Install && self.state == State::Form && self.h_edit != 0 {
            let mut buf = [0u16; 520];
            let n = unsafe { GetWindowTextW(self.h_edit, buf.as_mut_ptr(), buf.len() as i32) };
            if n > 0 {
                return String::from_utf16_lossy(&buf[..n as usize]);
            }
        }
        self.dir.display().to_string()
    }

    fn hit(&self, x: i32, y: i32) -> i32 {
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if self.state == State::Installing {
            return 0;
        }
        if inside(&self.primary_rect()) {
            return 1;
        }
        if self.state == State::Form && inside(&self.secondary_rect()) {
            return 2;
        }
        if self.mode == Mode::Install && self.state == State::Form {
            // 桌面快捷方式为必选项，不响应点击；仅开始菜单可选
            let (_, b) = self.chk_rects();
            let pad = self.sc(10);
            let wide_b = RECT { left: b.left, top: b.top - pad, right: b.left + self.sc(300), bottom: b.bottom + pad };
            if inside(&wide_b) {
                return 3;
            }
            if inside(&self.browse_rect()) {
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
                self.chk_startmenu = !self.chk_startmenu;
                unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
            }
            4 => {
                if let Some(p) = pick_folder(self.hwnd) {
                    self.dir = p;
                    self.old_hint = old_hint_text(&self.dir);
                    if self.h_edit != 0 {
                        let t = wide(&self.dir.display().to_string());
                        unsafe { SetWindowTextW(self.h_edit, t.as_ptr()) };
                    }
                    unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
                }
            }
            _ => {}
        }
    }

    fn primary_action(&mut self) {
        if self.state == State::Installing {
            return;
        }
        if self.state == State::Done {
            unsafe {
                DestroyWindow(self.hwnd);
            }
            return;
        }
        match self.mode {
            Mode::Install => {
                let raw = self.current_dir_text();
                let target = match validate_install_dir(&raw) {
                    Ok(p) => p,
                    Err(e) => {
                        self.err = Some(e);
                        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
                        return;
                    }
                };
                if let Err(e) = resolve_old_before_install(self.hwnd, &target, &self.opts) {
                    self.dir = target;
                    self.old_hint = old_hint_text(&self.dir);
                    if self.h_edit != 0 {
                        let t = wide(&self.dir.display().to_string());
                        unsafe { SetWindowTextW(self.h_edit, t.as_ptr()) };
                    }
                    self.err = Some(e);
                    unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
                    return;
                }
                self.dir = target;
                self.err = None;
                self.old_hint = old_hint_text(&self.dir);
                self.state = State::Installing;
                self.install_start = Instant::now();
                self.install_done = false;
                self.install_error = None;
                self.timer_on = true;
                unsafe {
                    if self.h_edit != 0 {
                        ShowWindow(self.h_edit, SW_HIDE);
                    }
                    SetTimer(self.hwnd, 1, 16, 0);
                    InvalidateRect(self.hwnd, std::ptr::null(), 0);
                }
            }
            Mode::Uninstall => {
                let uninst = self.dir.join(UNINSTALL_EXE_NAME);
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
                unsafe {
                    InvalidateRect(self.hwnd, std::ptr::null(), 0);
                }
            }
        }
    }

    fn on_timer(&mut self) {
        if self.state != State::Installing {
            return;
        }
        let elapsed = self.install_start.elapsed().as_secs_f32();
        let p = (elapsed / 1.8).min(1.0);
        if !self.install_done && p >= 0.55 {
            let res = do_install_custom(&self.dir, &self.opts, true, self.chk_startmenu);
            self.install_done = true;
            if let Err(e) = res {
                self.install_error = Some(e);
            }
        }
        if p >= 1.0 && self.install_done {
            unsafe {
                KillTimer(self.hwnd, 1);
            }
            self.timer_on = false;
            if let Some(e) = self.install_error.take() {
                self.state = State::Form;
                self.err = Some(e);
                if self.h_edit != 0 {
                    unsafe {
                        ShowWindow(self.h_edit, SW_SHOW);
                        SetFocus(self.h_edit);
                    }
                }
            } else {
                self.state = State::Done;
                self.err = None;
                if !self.opts.no_launch {
                    let exe = self.dir.join(APP_EXE_NAME);
                    launch_exe(&exe, &self.dir);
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

    unsafe fn fill_circle(&self, hdc: HDC, cx: i32, cy: i32, r: i32, br: HBRUSH) {
        let old_pen = SelectObject(hdc, self.pen_null);
        let old_br = SelectObject(hdc, br);
        Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_br);
    }

    unsafe fn draw(&self, hdc: HDC) {
        let w = self.width;
        let h = self.height;
        let pad = self.sc(PAD);
        SetBkMode(hdc, TRANSPARENT);
        self.fill(hdc, 0, 0, w, h, self.br_bg);
        if self.state == State::Installing {
            self.draw_installing(hdc);
            return;
        }

        // 顶部字标 + 版本文案
        SelectObject(hdc, self.fonts.brand);
        SetTextColor(hdc, C_INK);
        let mut rc_b = RECT { left: pad, top: self.sc(22), right: pad + self.sc(280), bottom: self.sc(22) + self.sc(30) };
        draw_text(hdc, "RD-EverSearch", &mut rc_b, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        SelectObject(hdc, self.fonts.hint);
        SetTextColor(hdc, C_MUTED);
        let tag = format!("图形界面版 {} · Windows x64", VERSION);
        let mut rc_v = RECT {
            left: w - pad - self.sc(260),
            top: self.sc(27),
            right: w - pad,
            bottom: self.sc(27) + self.sc(20),
        };
        draw_text(hdc, &tag, &mut rc_v, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // 右上角软件图标
        let icon_sz = self.sc(56);
        DrawIconEx(
            hdc,
            w - pad - icon_sz,
            self.sc(56),
            self.h_icon,
            icon_sz,
            icon_sz,
            0,
            0,
            DI_NORMAL,
        );

        // 标题
        let title = match (self.mode, self.state) {
            (Mode::Install, State::Form) => "安装 RD-EverSearch 到这台电脑",
            (Mode::Install, State::Done) => "安装完成",
            (Mode::Uninstall, State::Form) => "卸载 RD-EverSearch",
            (Mode::Uninstall, State::Done) => "已卸载",
            _ => "",
        };
        SelectObject(hdc, self.fonts.title);
        SetTextColor(hdc, C_INK);
        let mut rc_t = RECT {
            left: pad,
            top: self.sc(64),
            right: w - pad - icon_sz - self.sc(14),
            bottom: self.sc(64) + self.sc(42),
        };
        draw_text(hdc, title, &mut rc_t, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);

        // 说明段落
        let sub = match (self.mode, self.state) {
            (Mode::Install, State::Form) => {
                "RD-EverSearch：Rust × 大模型打造的轻量文件搜索，双击即用，按盘分列展示。\n可自定义安装位置；安装前会自动检查旧版本，并询问是否更新或卸载旧版本。"
            }
            (Mode::Install, State::Done) => {
                "RD-EverSearch 已安装到下面的位置，桌面快捷方式已创建，现在可以直接打开使用。"
            }
            (Mode::Uninstall, State::Form) => {
                "将移除 RD-EverSearch 程序、桌面和开始菜单快捷方式以及卸载登记。\n搜索索引缓存会保留，以后重新安装仍可直接使用。"
            }
            (Mode::Uninstall, State::Done) => "RD-EverSearch 已从这台电脑移除，感谢使用。",
            _ => "",
        };
        SelectObject(hdc, self.fonts.body);
        SetTextColor(hdc, C_MUTED);
        let mut rc_s = RECT {
            left: pad,
            top: self.sc(108),
            right: w - pad,
            bottom: self.sc(108) + self.sc(54),
        };
        draw_text(hdc, sub, &mut rc_s, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);

        // 位置面板
        let panel = self.location_panel();
        self.round_outline(hdc, panel, self.sc(12), self.br_panel, self.pen_hair);
        SelectObject(hdc, self.fonts.label);
        SetTextColor(hdc, C_MUTED);
        let cap = match (self.mode, self.state) {
            (Mode::Install, State::Form) => "安装位置（可自定义，默认：%LOCALAPPDATA%\\Programs\\RD-EverSearch）",
            (Mode::Install, State::Done) => "已安装到",
            _ => "卸载位置",
        };
        let mut rc_l = RECT {
            left: panel.left + self.sc(14),
            top: panel.top + self.sc(8),
            right: panel.right - self.sc(14),
            bottom: panel.top + self.sc(8) + self.sc(18),
        };
        draw_text(hdc, cap, &mut rc_l, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);

        if self.mode == Mode::Install && self.state == State::Form {
            // 路径由 EDIT 子控件显示；这里画「浏览…」按钮
            let br = self.browse_rect();
            let hot = self.hover == 4;
            self.round_outline(
                hdc,
                br,
                self.sc(8),
                if hot { self.br_accent_soft } else { self.br_panel_hover },
                self.pen_hair,
            );
            SelectObject(hdc, self.fonts.body);
            SetTextColor(hdc, if hot { C_ACCENT } else { C_INK });
            let mut rc_br = RECT { left: br.left, top: br.top, right: br.right, bottom: br.bottom };
            draw_text(hdc, "浏览…", &mut rc_br, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        } else {
            SelectObject(hdc, self.fonts.strong);
            SetTextColor(hdc, C_INK);
            let path = self.dir.display().to_string();
            let mut rc_p = RECT {
                left: panel.left + self.sc(14),
                top: panel.top + self.sc(30),
                right: panel.right - self.sc(14),
                bottom: panel.top + self.sc(30) + self.sc(24),
            };
            draw_text(hdc, &path, &mut rc_p, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }

        // 旧版本检测提示（安装表单）
        if self.mode == Mode::Install && self.state == State::Form {
            let detected = self.old_hint.starts_with("检测到");
            SelectObject(hdc, self.fonts.label);
            SetTextColor(hdc, if detected { C_ACCENT } else { C_MUTED });
            let mut rc_h = RECT {
                left: pad + self.sc(2),
                top: self.sc(252),
                right: w - pad,
                bottom: self.sc(252) + self.sc(20),
            };
            draw_text(hdc, &self.old_hint, &mut rc_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }

        // 复选框（仅安装向导表单）
        if self.mode == Mode::Install && self.state == State::Form {
            let (a, b) = self.chk_rects();
            self.draw_check(hdc, a, true, false, "创建桌面快捷方式（安装后自动创建）");
            self.draw_check(hdc, b, self.chk_startmenu, self.hover == 3, "创建开始菜单快捷方式");
        }

        // 错误提示
        if let Some(e) = &self.err {
            SelectObject(hdc, self.fonts.label);
            SetTextColor(hdc, C_ACCENT);
            let mut rc_e = RECT {
                left: pad,
                top: self.sc(346),
                right: w - pad,
                bottom: self.sc(346) + self.sc(24),
            };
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
            (Mode::Install, State::Form) => "可自定义安装位置 · 安装前自动检查旧版本 · 无需管理员权限",
            (Mode::Install, State::Done) => "桌面快捷方式已创建 · 之后从桌面或开始菜单打开即可",
            (Mode::Uninstall, State::Form) => "仅移除本程序 · 不会删除搜索缓存",
            (Mode::Uninstall, State::Done) => "搜索索引缓存已保留 · 重新安装可继续使用",
            _ => "",
        };
        let mut rc_f = RECT {
            left: pad,
            top: pr.top,
            right: pr.left - self.sc(16),
            bottom: pr.bottom,
        };
        draw_text(hdc, foot, &mut rc_f, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    }

    /// 安装过场动画：旋转光点 + 软件图标 + 进度条
    unsafe fn draw_installing(&self, hdc: HDC) {
        let w = self.width;
        let pad = self.sc(PAD);
        SetBkMode(hdc, TRANSPARENT);

        SelectObject(hdc, self.fonts.brand);
        SetTextColor(hdc, C_INK);
        let mut rc_b = RECT { left: pad, top: self.sc(22), right: pad + self.sc(280), bottom: self.sc(22) + self.sc(30) };
        draw_text(hdc, "RD-EverSearch", &mut rc_b, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        SelectObject(hdc, self.fonts.hint);
        SetTextColor(hdc, C_MUTED);
        let tag = format!("正在安装 · {}", VERSION);
        let mut rc_v = RECT {
            left: w - pad - self.sc(240),
            top: self.sc(27),
            right: w - pad,
            bottom: self.sc(27) + self.sc(20),
        };
        draw_text(hdc, &tag, &mut rc_v, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        let elapsed = self.install_start.elapsed().as_secs_f32();
        let p = (elapsed / 1.8).min(1.0);
        let cx = w / 2;
        let size = self.sc(88);
        let icon_y = self.sc(118);
        let center_y = icon_y + size / 2;

        // 中央柔和圆底
        let halo = self.sc(78);
        let halo_rc = RECT {
            left: cx - halo,
            top: center_y - halo,
            right: cx + halo,
            bottom: center_y + halo,
        };
        self.round_outline(hdc, halo_rc, halo, self.br_panel, self.pen_hair);

        // 旋转光点
        let orbit_r = self.sc(67) as f32;
        for k in 0..12 {
            let ang = elapsed * 3.1 + (k as f32) * std::f32::consts::TAU / 12.0;
            let dx = (ang.cos() * orbit_r) as i32;
            let dy = (ang.sin() * orbit_r) as i32;
            let br = if k < 3 {
                self.br_accent
            } else if k < 6 {
                self.br_accent_soft
            } else {
                self.br_panel_hover
            };
            self.fill_circle(hdc, cx + dx, center_y + dy, self.sc(if k < 3 { 4 } else { 3 }).max(2), br);
        }

        // 中央软件图标
        DrawIconEx(hdc, cx - size / 2, icon_y, self.h_icon, size, size, 0, 0, DI_NORMAL);

        // 标题
        SelectObject(hdc, self.fonts.title);
        SetTextColor(hdc, C_INK);
        let mut rc_t = RECT {
            left: pad,
            top: self.sc(246),
            right: w - pad,
            bottom: self.sc(246) + self.sc(38),
        };
        draw_text(hdc, "正在安装 RD-EverSearch", &mut rc_t, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // 阶段状态文案
        let status = if p < 0.30 {
            "准备安装文件…"
        } else if p < 0.55 {
            "写入程序与卸载组件…"
        } else if p < 0.80 {
            "创建桌面快捷方式…"
        } else {
            "正在完成安装…"
        };
        SelectObject(hdc, self.fonts.body);
        SetTextColor(hdc, C_MUTED);
        let mut rc_st = RECT {
            left: pad,
            top: self.sc(292),
            right: w - pad,
            bottom: self.sc(292) + self.sc(24),
        };
        draw_text(hdc, status, &mut rc_st, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // 进度条
        let bar_w = self.sc(360);
        let bar_h = self.sc(8).max(6);
        let bar_x = cx - bar_w / 2;
        let bar_y = self.sc(340);
        let track = RECT { left: bar_x, top: bar_y, right: bar_x + bar_w, bottom: bar_y + bar_h };
        self.round_fill(hdc, track, bar_h / 2, self.br_panel_hover);
        let fw = (bar_w as f32 * p).round() as i32;
        if fw > 0 {
            let fill = RECT {
                left: bar_x,
                top: bar_y,
                right: bar_x + fw.max(bar_h).min(bar_w),
                bottom: bar_y + bar_h,
            };
            self.round_fill(hdc, fill, bar_h / 2, self.br_accent);
        }

        // 百分比
        SelectObject(hdc, self.fonts.strong);
        SetTextColor(hdc, C_ACCENT);
        let pct = format!("{}%", (p * 100.0).round() as i32);
        let mut rc_pct = RECT {
            left: bar_x,
            top: bar_y - self.sc(28),
            right: bar_x + bar_w,
            bottom: bar_y - self.sc(4),
        };
        draw_text(hdc, &pct, &mut rc_pct, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // 底部说明
        SelectObject(hdc, self.fonts.hint);
        SetTextColor(hdc, C_MUTED);
        let mut rc_f = RECT {
            left: pad,
            top: self.sc(402),
            right: w - pad,
            bottom: self.sc(402) + self.sc(22),
        };
        draw_text(
            hdc,
            "请稍候 · 安装过程不联网，也不会修改系统文件",
            &mut rc_f,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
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

/// 按向导选择创建快捷方式；桌面快捷方式由调用方始终传入 true（必选）
fn do_install_custom(dir: &Path, opts: &Opts, desktop: bool, startmenu: bool) -> Result<(), String> {
    let mut o = opts.clone();
    o.no_shortcuts = true;
    o.no_launch = true;
    do_install(dir, &o)?;
    let exe = dir.join(APP_EXE_NAME);
    if desktop && !opts.no_shortcuts {
        if let Some(d) = desktop_dir(opts) {
            let _ = fs::create_dir_all(&d);
            unsafe { create_shortcut(&d.join("RD-EverSearch.lnk"), &exe, dir)? };
        }
    }
    if startmenu && !opts.no_shortcuts {
        if let Some(d) = start_menu_dir(opts) {
            let _ = fs::create_dir_all(&d);
            unsafe { create_shortcut(&d.join("RD-EverSearch.lnk"), &exe, dir)? };
        }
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