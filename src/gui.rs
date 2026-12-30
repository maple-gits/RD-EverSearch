//! 原生 Win32 图形界面（零第三方依赖）— Apple SwiftUI 视觉语言。
//!
//! 设计规则参考 SwiftUI / macOS HIG：
//! - 语义色：分组背景 `#F5F5F7`、纯白卡片、主文字 `#1D1D1F`、次文字 `#6E6E73`、
//!   系统蓝 `#007AFF` 作为唯一强调色，系统绿 `#34C759` 表示就绪、系统橙 `#FF9F0A` 表示索引中
//! - 层级：大标题 + 次级说明 + 胶囊控件；圆角卡片配细分隔线与轻投影，克制留白
//! - 控件：搜索框聚焦时显示蓝色描边与柔和光环；列表选中行是系统蓝圆角胶囊反白字，
//!   悬停行是分组灰胶囊；顶部悬浮搜索卡片 + 底部半透明感状态栏
//! - 结构：首页居中欢迎区（App 图标、标题、示例查询胶囊、各盘状态卡片）；
//!   结果区每个盘一张独立圆角卡片按盘分列；底栏显示状态、快捷键与完整路径
//!
//! 纯 FFI 调用 user32 / gdi32 / kernel32 / shell32，不链接任何运行时库，单个 exe 只有几百 KB。
#![allow(non_snake_case)]

use crate::index::{Index, Source};
use crate::query::{self, Query};
use crate::sys::wide;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

type HWND = isize;
type HINSTANCE = isize;
type HDC = isize;
type HFONT = isize;
type HBRUSH = isize;
type HICON = isize;
type HCURSOR = isize;
type HMENU = isize;
type HPEN = isize;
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
struct SCROLLINFO {
    cbSize: u32,
    fMask: u32,
    nMin: i32,
    nMax: i32,
    nPage: u32,
    nPos: i32,
    nTrackPos: i32,
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: u32,
    dwFlags: u32,
    hwndTrack: HWND,
    dwHoverTime: u32,
}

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
    fn PostMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> i32;
    fn SendMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> i32;
    fn UpdateWindow(hWnd: HWND) -> i32;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> i32;
    fn MoveWindow(hWnd: HWND, X: i32, Y: i32, nWidth: i32, nHeight: i32, bRepaint: i32) -> i32;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> i32;
    fn SetFocus(hWnd: HWND) -> HWND;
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
    fn SetScrollInfo(hWnd: HWND, nBar: i32, lpsi: *const SCROLLINFO, redraw: i32) -> i32;
    fn ShowScrollBar(hWnd: HWND, nBar: i32, bShow: i32) -> i32;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn CallWindowProcW(lpPrevWndFunc: isize, hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn SetForegroundWindow(hWnd: HWND) -> i32;
    fn BringWindowToTop(hWnd: HWND) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> i32;
    fn SystemParametersInfoW(uiAction: u32, uiParam: u32, pvParam: *mut c_void, fWinIni: u32) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(hMenu: HMENU, uFlags: u32, uIDNewItem: usize, lpNewItem: *const u16) -> i32;
    fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: u32,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> i32;
    fn DestroyMenu(hMenu: HMENU) -> i32;
    fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> i32;
    fn OpenClipboard(hWnd: HWND) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(uFormat: u32, hMem: isize) -> isize;
    fn CloseClipboard() -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> isize;
    fn GlobalLock(hMem: isize) -> *mut c_void;
    fn GlobalUnlock(hMem: isize) -> i32;
    fn GlobalFree(hMem: isize) -> isize;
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
    fn GetStockObject(i: i32) -> isize;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: u32) -> HPEN;
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> i32;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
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
}

// ---------- 常量 ----------
const WM_NULL: u32 = 0x0000;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_COMMAND: u32 = 0x0111;
const WM_VSCROLL: u32 = 0x0115;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;

const WM_APP: u32 = 0x8000;
const WM_APP_INDEXING: u32 = WM_APP + 1;
const WM_APP_INDEX_DONE: u32 = WM_APP + 2;
const WM_APP_INDEX_ALL_DONE: u32 = WM_APP + 3;
const WM_APP_OPEN: u32 = WM_APP + 4;
const WM_APP_NAV: u32 = WM_APP + 5;
const WM_APP_REBUILD: u32 = WM_APP + 6;
const WM_APP_FOCUS: u32 = WM_APP + 7;
const WM_APP_REFRESH: u32 = WM_APP + 8;

const EN_CHANGE: u32 = 0x0300;
const EM_SETCUEBANNER: u32 = 0x1501;
const ID_EDIT: i32 = 101;

const ID_MENU_OPEN: usize = 201;
const ID_MENU_LOCATE: usize = 202;
const ID_MENU_COPY_PATH: usize = 203;
const MF_STRING: u32 = 0x0000;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

const GWLP_USERDATA: i32 = -21;
const GWLP_WNDPROC: i32 = -4;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const ES_AUTOHSCROLL: u32 = 0x0080;

const CS_VREDRAW: u32 = 0x1;
const CS_HREDRAW: u32 = 0x2;
const CS_DBLCLKS: u32 = 0x8;

const SW_SHOWNORMAL: i32 = 1;

const SB_VERT: i32 = 1;
const SIF_RANGE: u32 = 0x1;
const SIF_PAGE: u32 = 0x2;
const SIF_POS: u32 = 0x4;
const SIF_DISABLENOSCROLL: u32 = 0x8;
const SB_LINEUP: i32 = 0;
const SB_LINEDOWN: i32 = 1;
const SB_PAGEUP: i32 = 2;
const SB_PAGEDOWN: i32 = 3;
const SB_THUMBPOSITION: i32 = 4;
const SB_THUMBTRACK: i32 = 5;
const SB_TOP: i32 = 6;
const SB_BOTTOM: i32 = 7;

const DT_LEFT: u32 = 0x0;
const DT_CENTER: u32 = 0x1;
const DT_VCENTER: u32 = 0x4;
const DT_SINGLELINE: u32 = 0x20;
const DT_NOPREFIX: u32 = 0x800;
const DT_END_ELLIPSIS: u32 = 0x8000;
const DT_PATH_ELLIPSIS: u32 = 0x4000;

const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const PS_NULL: i32 = 5;
const NULL_BRUSH_STOCK: i32 = 5;
const LOGPIXELSX: i32 = 88;
const TME_LEAVE: u32 = 0x2;

const WM_SETFONT: u32 = 0x0030;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}
// SwiftUI / macOS HIG 语义色板：分组背景 + 纯白卡片 + 系统蓝强调 + 系统绿/橙状态
const C_BG: u32 = rgb(245, 245, 247); // #F5F5F7 systemGroupedBackground
const C_CARD: u32 = rgb(255, 255, 255);
const C_INK: u32 = rgb(29, 29, 31); // #1D1D1F label
const C_MUTED: u32 = rgb(110, 110, 115); // #6E6E73 secondaryLabel
const C_FAINT: u32 = rgb(134, 134, 139); // #86868B tertiaryLabel
const C_HAIR: u32 = rgb(210, 210, 215); // #D2D2D7 separator / border
const C_SEP: u32 = rgb(229, 229, 234); // #E5E5EA hairline divider
const C_ACCENT: u32 = rgb(0, 122, 255); // #007AFF systemBlue
const C_ACCENT_SOFT: u32 = rgb(229, 241, 255); // #E5F1FF blue tint / focus halo
const C_HOVER: u32 = rgb(242, 242, 247); // #F2F2F7 fill hover
const C_PILL: u32 = rgb(242, 242, 247); // #F2F2F7 secondary fill
const C_FILL: u32 = rgb(233, 233, 238); // #E9E9EE quaternary fill (capsule button)
const C_FOOTER: u32 = rgb(250, 250, 252); // #FAFAFC status bar material
const C_SHADOW: u32 = rgb(234, 234, 239); // #EAEAEF subtle card shadow
const C_ON_ACCENT_MUTED: u32 = rgb(214, 232, 255); // white 84% on systemBlue
const C_OK: u32 = rgb(52, 199, 89); // #34C759 systemGreen
const C_WARN: u32 = rgb(255, 159, 10); // #FF9F0A systemOrange

// 100% DPI 下的基准尺寸，实际按 DPI 缩放
const WINDOW_W: i32 = 1200;
const WINDOW_H: i32 = 780;
const PAD_X: i32 = 28;
const SEARCH_CARD_Y: i32 = 16;
const SEARCH_CARD_H: i32 = 54;
const CARD_TOP: i32 = 88;
const CARD_HEADER_H: i32 = 60;
const ROW_H: i32 = 46;
const FOOTER_H: i32 = 78; // 顶部状态行 48 + 底部完整路径行 30
const FOOTER_TOP_H: i32 = 48;
const COL_GAP: i32 = 16;
const MIN_COL_W: i32 = 160;
const ROW_INSET: i32 = 10;
const CARD_INSET: i32 = 8;
const PER_COL_CAP: usize = 1000;

const SAMPLE_QUERIES: [&str; 3] = ["*.pdf", "ext:png is:dir", "-ext:tmp"];

const FACE_DISPLAY: &str = "Segoe UI Variable Display";
const FACE_TEXT: &str = "Segoe UI Variable Text";

static OLD_EDIT_PROC: AtomicIsize = AtomicIsize::new(0);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Copy, PartialEq)]
enum SlotState {
    Pending,
    Indexing,
    Ready,
}

#[derive(Clone, Default)]
struct ColResult {
    total: usize,
    hits: Vec<u32>,
}

struct HomeLayout {
    icon_y: i32,
    title_y: i32,
    sub_y: i32,
    chip_y: i32,
    pill_y: i32,
}

struct Fonts {
    search: HFONT,
    drive: HFONT,
    title: HFONT,
    name: HFONT,
    row: HFONT,
    count: HFONT,
    label: HFONT,
    sub: HFONT,
    foot: HFONT,
    hint: HFONT,
}

struct RefreshPayload {
    k: usize,
    gen: u64,
    base_len: usize,
    delta: Vec<crate::walk::DeltaEntry>,
}

static REFRESH_QUEUE: OnceLock<Mutex<VecDeque<RefreshPayload>>> = OnceLock::new();

fn refresh_queue() -> &'static Mutex<VecDeque<RefreshPayload>> {
    REFRESH_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

struct App {
    hwnd: HWND,
    h_edit: HWND,
    h_icon_home: HICON,
    scale: i32,
    drives: Vec<String>,
    labels: Vec<Option<String>>,
    slots: Vec<SlotState>,
    indexes: Vec<Option<Arc<Index>>>,
    shared: Arc<Mutex<Vec<Option<Arc<Index>>>>>,
    generation: u64,
    results: Vec<ColResult>,
    total: usize,
    query_ms: f64,
    query_active: bool,
    indexing: bool,
    indexing_drive: Option<usize>,
    scroll: i32,
    sel_col: usize,
    sel_row: usize,
    hover: Option<(usize, usize)>,
    hover_chip: Option<usize>,
    tracking: bool,
    path_copied: bool,
    search_focused: bool,
    sb_shown: bool,
    width: i32,
    height: i32,
    fonts: Fonts,
    br_bg: HBRUSH,
    br_card: HBRUSH,
    br_hair: HBRUSH,
    br_sep: HBRUSH,
    br_accent: HBRUSH,
    br_hover: HBRUSH,
    br_pill: HBRUSH,
    br_fill: HBRUSH,
    br_accent_soft: HBRUSH,
    br_ok: HBRUSH,
    br_warn: HBRUSH,
    br_shadow: HBRUSH,
    br_footer: HBRUSH,
    pen_null: HPEN,
    pen_hair: HPEN,
    pen_accent: HPEN,
    pen_muted: HPEN,
    pen_white: HPEN,
}

unsafe fn mk_font(face: &str, px: i32, weight: i32) -> HFONT {
    let f = wide(face);
    CreateFontW(
        -px.max(1),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        0,
        5,
        f.as_ptr(),
    )
}

// ============================ 入口 ============================

pub fn run(drives: Option<Vec<String>>) {
    let drives = drives.unwrap_or_else(crate::sys::fixed_drives);
    if drives.is_empty() {
        return;
    }
    let n = drives.len();
    let shared: Arc<Mutex<Vec<Option<Arc<Index>>>>> =
        Arc::new(Mutex::new((0..n).map(|_| None).collect()));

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

        let hinstance = crate::sys::GetModuleHandleW(std::ptr::null());
        let cursor = LoadCursorW(0, 32512 as *const u16); // IDC_ARROW
        let icon = {
            let ico = LoadImageW(hinstance, 1 as *const u16, 1, 256, 256, 0);
            if ico != 0 {
                ico
            } else {
                let fallback = LoadIconW(hinstance, 1 as *const u16);
                if fallback != 0 {
                    fallback
                } else {
                    LoadIconW(0, 32512 as *const u16) // 回退：IDI_APPLICATION
                }
            }
        };
        // 首页大图标单独按逻辑尺寸加载，避免把小尺寸 HICON 放大后发糊
        let home_d = sc(76);
        let h_icon_home = {
            let hi = LoadImageW(hinstance, 1 as *const u16, 1, home_d, home_d, 0);
            if hi != 0 { hi } else { icon }
        };
        let class_name = wide("RDEverSearchMainWindowClass");
        let bg_brush = CreateSolidBrush(C_BG);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: wndproc as *const () as usize,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon,
            hCursor: cursor,
            hbrBackground: bg_brush,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon,
        };
        let atom = RegisterClassExW(&wc);
        if atom == 0 {
            DeleteObject(bg_brush);
            return;
        }

        let title = wide("RD-EverSearch — 轻量文件搜索");
        // 初始窗口按工作区大小收一收，避免在 150% 缩放的 1080p 屏上顶出屏幕
        let mut work: RECT = zeroed();
        let (mut init_w, mut init_h) = (sc(WINDOW_W), sc(WINDOW_H));
        if SystemParametersInfoW(0x0030, 0, &mut work as *mut RECT as *mut c_void, 0) != 0 {
            let wa_w = work.right - work.left;
            let wa_h = work.bottom - work.top;
            if wa_w > 0 && wa_h > 0 {
                init_w = init_w.min(wa_w * 90 / 100);
                init_h = init_h.min(wa_h * 90 / 100);
            }
        }
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VSCROLL | WS_CLIPCHILDREN | WS_VISIBLE,
            0x8000_0000u32 as i32, // CW_USEDEFAULT
            0x8000_0000u32 as i32,
            init_w,
            init_h,
            0,
            0,
            hinstance,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            DeleteObject(bg_brush);
            return;
        }

        // 字体：SwiftUI 风格的 SF Pro 层级在 Windows 上映射为 Segoe UI Variable，
        // 中文由 GDI 自动回退到微软雅黑
        let fonts = Fonts {
            search: mk_font(FACE_TEXT, sc(19), 400),
            drive: mk_font(FACE_DISPLAY, sc(17), 700),
            title: mk_font(FACE_DISPLAY, sc(28), 700),
            name: mk_font(FACE_TEXT, sc(15), 700),
            row: mk_font(FACE_TEXT, sc(13), 400),
            count: mk_font(FACE_TEXT, sc(12), 400),
            label: mk_font(FACE_TEXT, sc(13), 400),
            sub: mk_font(FACE_TEXT, sc(14), 400),
            foot: mk_font(FACE_TEXT, sc(12), 400),
            hint: mk_font(FACE_TEXT, sc(12), 500),
        };

        // 搜索框（无边框的原生 EDIT，中文输入法可用；底色与白色搜索卡片一致）
        let edit_cls = wide("EDIT");
        let h_edit = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL | WS_TABSTOP,
            0,
            0,
            sc(400),
            sc(32),
            hwnd,
            ID_EDIT as HMENU,
            hinstance,
            std::ptr::null_mut(),
        );
        SendMessageW(h_edit, WM_SETFONT, fonts.search as WPARAM, 1);
        let cue = wide("搜索文件名，例如 *.pdf 或 ext:png is:dir");
        SendMessageW(h_edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);

        let labels: Vec<Option<String>> = drives.iter().map(|d| crate::sys::volume_label(d)).collect();

        let app = Box::new(App {
            hwnd,
            h_edit,
            h_icon_home,
            scale,
            drives: drives.clone(),
            labels,
            slots: vec![SlotState::Pending; n],
            indexes: (0..n).map(|_| None).collect(),
            shared: shared.clone(),
            generation: 0,
            results: vec![ColResult::default(); n],
            total: 0,
            query_ms: 0.0,
            query_active: false,
            indexing: true,
            indexing_drive: None,
            scroll: 0,
            sel_col: 0,
            sel_row: 0,
            hover: None,
            hover_chip: None,
            tracking: false,
            path_copied: false,
            search_focused: true,
            sb_shown: true,
            width: 0,
            height: 0,
            fonts,
            br_bg: CreateSolidBrush(C_BG),
            br_card: CreateSolidBrush(C_CARD),
            br_hair: CreateSolidBrush(C_HAIR),
            br_sep: CreateSolidBrush(C_SEP),
            br_accent: CreateSolidBrush(C_ACCENT),
            br_hover: CreateSolidBrush(C_HOVER),
            br_pill: CreateSolidBrush(C_PILL),
            br_fill: CreateSolidBrush(C_FILL),
            br_accent_soft: CreateSolidBrush(C_ACCENT_SOFT),
            br_ok: CreateSolidBrush(C_OK),
            br_warn: CreateSolidBrush(C_WARN),
            br_shadow: CreateSolidBrush(C_SHADOW),
            br_footer: CreateSolidBrush(C_FOOTER),
            pen_null: CreatePen(PS_NULL, 0, 0),
            pen_hair: CreatePen(0, 1, C_HAIR),
            pen_accent: CreatePen(0, sc(2).max(2), C_ACCENT),
            pen_muted: CreatePen(0, sc(2).max(2), C_MUTED),
            pen_white: CreatePen(0, sc(3).max(2), C_CARD),
        });
        let ptr = Box::into_raw(app);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        MAIN_HWND.store(hwnd, Ordering::Relaxed);

        // 子类化搜索框：截获方向键 / Enter / Esc / F5 / 滚轮 / 焦点
        let old = SetWindowLongPtrW(h_edit, GWLP_WNDPROC, edit_proc as *const () as usize as isize);
        OLD_EDIT_PROC.store(old, Ordering::Relaxed);

        // 初始布局
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        let app_ref = &mut *ptr;
        app_ref.width = rc.right - rc.left;
        app_ref.height = rc.bottom - rc.top;
        app_ref.layout_edit();
        app_ref.sync_scrollbar();

        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        // 从终端启动时把窗口提到最前，避免用户只看到终端
        SetForegroundWindow(hwnd);
        BringWindowToTop(hwnd);
        SetFocus(h_edit);

        // 后台线程按盘建索引（先查缓存，缓存未命中才扫盘；缓存加载后再后台补齐新文件）
        spawn_indexer(hwnd, shared, drives, false, 0);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DeleteObject(bg_brush);
    }
}

fn spawn_indexer(
    hwnd: HWND,
    shared: Arc<Mutex<Vec<Option<Arc<Index>>>>>,
    drives: Vec<String>,
    fresh: bool,
    generation: u64,
) {
    std::thread::spawn(move || {
        for (k, d) in drives.iter().enumerate() {
            unsafe {
                PostMessageW(hwnd, WM_APP_INDEXING, k, 0);
            }
            let idx = crate::build::build_quiet(d, fresh);
            {
                let mut g = shared.lock().unwrap();
                g[k] = Some(Arc::new(idx));
            }
            unsafe {
                PostMessageW(hwnd, WM_APP_INDEX_DONE, k, 0);
            }
        }
        unsafe {
            PostMessageW(hwnd, WM_APP_INDEX_ALL_DONE, 0, 0);
        }

        if fresh {
            return;
        }

        // 启动增量刷新：先让界面立刻用上缓存，再在后台逐盘扫描新增文件/目录。
        // 扫描过程只借用已有索引（不复制），临时内存只有 4 B/条的排序下标数组；
        // 结果通过 WM_APP_REFRESH 交回 UI 线程原地追加，并异步写回缓存。
        for k in 0..drives.len() {
            let arc = {
                let g = shared.lock().unwrap();
                g.get(k)
                    .and_then(|o| o.as_ref())
                    .filter(|a| a.source == Source::Cache)
                    .cloned()
            };
            let Some(arc) = arc else {
                continue;
            };
            let base_len = arc.len();
            let delta = crate::walk::scan_new_entries(&arc);
            drop(arc);
            if delta.is_empty() {
                continue;
            }
            refresh_queue()
                .lock()
                .unwrap()
                .push_back(RefreshPayload {
                    k,
                    gen: generation,
                    base_len,
                    delta,
                });
            unsafe {
                PostMessageW(hwnd, WM_APP_REFRESH, 0, 0);
            }
        }
    });
}

// ============================ 消息处理 ============================

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let main = MAIN_HWND.load(Ordering::Relaxed);
    if msg == WM_KEYDOWN {
        let vk = wparam as i32;
        match vk {
            0x0D => {
                SendMessageW(main, WM_APP_OPEN, 0, 0);
                return 0;
            }
            0x28 => {
                SendMessageW(main, WM_APP_NAV, 1, 0);
                return 0;
            }
            0x26 => {
                SendMessageW(main, WM_APP_NAV, (-1i32) as usize, 0);
                return 0;
            }
            0x25 => {
                SendMessageW(main, WM_APP_NAV, 2, 0);
                return 0;
            }
            0x27 => {
                SendMessageW(main, WM_APP_NAV, 3, 0);
                return 0;
            }
            0x74 => {
                SendMessageW(main, WM_APP_REBUILD, 0, 0);
                return 0;
            }
            0x1B => {
                // Esc 清空搜索框
                SetWindowTextW(hwnd, wide("").as_ptr());
                return 0;
            }
            _ => {}
        }
    } else if msg == WM_MOUSEWHEEL {
        return SendMessageW(main, msg, wparam, lparam);
    } else if msg == WM_SETFOCUS || msg == WM_KILLFOCUS {
        PostMessageW(main, WM_APP_FOCUS, if msg == WM_SETFOCUS { 1 } else { 0 }, 0);
    }
    CallWindowProcW(OLD_EDIT_PROC.load(Ordering::Relaxed), hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    match msg {
        WM_SIZE => {
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            app.width = rc.right - rc.left;
            app.height = rc.bottom - rc.top;
            app.layout_edit();
            app.update_scrollbar();
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_PAINT => {
            app.on_paint();
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, C_INK);
            SetBkColor(hdc, C_CARD);
            app.br_card as LRESULT
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == ID_EDIT && code == EN_CHANGE {
                app.refresh_results();
                app.update_scrollbar();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            } else if code == 0 {
                match id as usize {
                    ID_MENU_OPEN => app.open_selected(),
                    ID_MENU_LOCATE => app.locate_selected(),
                    ID_MENU_COPY_PATH => app.copy_selected_path(),
                    _ => {}
                }
            }
            0
        }
        WM_VSCROLL => {
            app.on_vscroll(wparam);
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_MOUSEWHEEL => {
            if app.show_columns() {
                let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
                let step = if delta == 0 { 0 } else { (delta / 120) * 3 };
                app.scroll -= step;
                app.update_scrollbar();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hv = if app.show_columns() { app.hit_row(x, y) } else { None };
            let hc = if app.show_columns() { None } else { app.chip_at(x, y) };
            if hv != app.hover || hc != app.hover_chip {
                app.hover = hv;
                app.hover_chip = hc;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            if !app.tracking {
                app.tracking = true;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            0
        }
        WM_MOUSELEAVE => {
            app.tracking = false;
            if app.hover.is_some() || app.hover_chip.is_some() {
                app.hover = None;
                app.hover_chip = None;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            app.on_click(lparam, false);
            0
        }
        WM_LBUTTONDBLCLK => {
            app.on_click(lparam, true);
            0
        }
        WM_RBUTTONUP => {
            app.on_right_click(lparam);
            0
        }
        WM_APP_FOCUS => {
            let focused = wparam != 0;
            if focused != app.search_focused {
                app.search_focused = focused;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_APP_INDEXING => {
            let k = wparam;
            if k < app.slots.len() {
                app.slots[k] = SlotState::Indexing;
                app.indexing_drive = Some(k);
            }
            app.indexing = true;
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_APP_INDEX_DONE => {
            let k = wparam;
            if k < app.slots.len() {
                if let Some(arc) = app.shared.lock().unwrap()[k].clone() {
                    app.indexes[k] = Some(arc);
                }
                app.slots[k] = SlotState::Ready;
            }
            app.indexing_drive = None;
            app.refresh_results();
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_APP_INDEX_ALL_DONE => {
            app.indexing = false;
            app.indexing_drive = None;
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_APP_OPEN => {
            app.open_selected();
            0
        }
        WM_APP_NAV => {
            app.nav(wparam as isize as i32);
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_APP_REBUILD => {
            app.rebuild();
            0
        }
        WM_APP_REFRESH => {
            let payload = refresh_queue().lock().unwrap().pop_front();
            if let Some(p) = payload {
                if p.gen == app.generation
                    && p.k < app.indexes.len()
                    && app.slots[p.k] == SlotState::Ready
                {
                    app.apply_refresh(p);
                }
            }
            0
        }
        WM_DESTROY => {
            app.cleanup();
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ============================ App 实现 ============================

impl App {
    fn sc(&self, v: i32) -> i32 {
        (v * self.scale + 50) / 100
    }

    fn card_top(&self) -> i32 {
        self.sc(CARD_TOP)
    }
    fn card_bottom(&self) -> i32 {
        self.height - self.footer_h() - self.sc(12)
    }
    fn header_h(&self) -> i32 {
        self.sc(CARD_HEADER_H)
    }
    fn row_h(&self) -> i32 {
        self.sc(ROW_H)
    }
    fn footer_h(&self) -> i32 {
        self.sc(FOOTER_H)
    }
    fn pad_x(&self) -> i32 {
        self.sc(PAD_X)
    }
    fn rows_top(&self) -> i32 {
        self.card_top() + self.header_h()
    }
    fn rows_bottom(&self) -> i32 {
        self.card_bottom() - self.sc(CARD_INSET)
    }
    fn vis_rows(&self) -> i32 {
        ((self.rows_bottom() - self.rows_top()) / self.row_h()).max(1)
    }
    fn show_columns(&self) -> bool {
        self.query_active && self.total > 0
    }
    fn col_geom(&self) -> (i32, i32) {
        let n = self.slots.len().max(1) as i32;
        let pad = self.pad_x();
        let gap = self.sc(COL_GAP);
        let avail = self.width - 2 * pad - (n - 1) * gap;
        let cw = (avail / n).max(self.sc(MIN_COL_W));
        (cw, gap)
    }
    fn col_x(&self, c: usize) -> i32 {
        let (cw, gap) = self.col_geom();
        self.pad_x() + c as i32 * (cw + gap)
    }
    fn search_card_rect(&self) -> (i32, i32, i32, i32) {
        let pad = self.pad_x();
        let y = self.sc(SEARCH_CARD_Y);
        (pad, y, self.width - pad, y + self.sc(SEARCH_CARD_H))
    }

    fn home_layout(&self) -> HomeLayout {
        let icon_d = self.sc(76);
        let title_h = self.sc(42);
        let sub_h = self.sc(24);
        let chip_h = self.sc(36);
        let pill_h = self.sc(48);
        let block = icon_d
            + self.sc(18)
            + title_h
            + self.sc(4)
            + sub_h
            + self.sc(18)
            + chip_h
            + self.sc(28)
            + pill_h;
        let area_top = self.card_top();
        let area_bottom = self.height - self.footer_h();
        let y = area_top + ((area_bottom - area_top - block) / 2).max(self.sc(16)) - self.sc(8);
        let icon_y = y;
        let title_y = icon_y + icon_d + self.sc(18);
        let sub_y = title_y + title_h + self.sc(4);
        let chip_y = sub_y + sub_h + self.sc(18);
        let pill_y = chip_y + chip_h + self.sc(28);
        HomeLayout { icon_y, title_y, sub_y, chip_y, pill_y }
    }

    fn layout_edit(&self) {
        let (cx0, cy0, cx1, cy1) = self.search_card_rect();
        let card_h = cy1 - cy0;
        let edit_h = self.sc(32);
        let edit_y = cy0 + (card_h - edit_h) / 2;
        unsafe {
            let dc = GetDC(self.hwnd);
            let pill_w = if dc != 0 {
                let old = SelectObject(dc, self.fonts.hint);
                let pw = text_w(dc, "F5 重建") + self.sc(24);
                SelectObject(dc, old);
                ReleaseDC(self.hwnd, dc);
                pw
            } else {
                self.sc(72)
            };
            let left = cx0 + self.sc(52);
            let right = cx1 - self.sc(14) - pill_w - self.sc(10);
            MoveWindow(self.h_edit, left, edit_y, (right - left).max(80), edit_h, 1);
        }
    }

    fn cleanup(&mut self) {
        unsafe {
            for h in [
                self.fonts.search,
                self.fonts.drive,
                self.fonts.title,
                self.fonts.name,
                self.fonts.row,
                self.fonts.count,
                self.fonts.label,
                self.fonts.sub,
                self.fonts.foot,
                self.fonts.hint,
            ] {
                DeleteObject(h);
            }
            for b in [
                self.br_bg,
                self.br_card,
                self.br_hair,
                self.br_sep,
                self.br_accent,
                self.br_hover,
                self.br_pill,
                self.br_fill,
                self.br_accent_soft,
                self.br_ok,
                self.br_warn,
                self.br_shadow,
                self.br_footer,
            ] {
                DeleteObject(b);
            }
            for p in [
                self.pen_null,
                self.pen_hair,
                self.pen_accent,
                self.pen_muted,
                self.pen_white,
            ] {
                DeleteObject(p);
            }
        }
    }

    fn rebuild(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        let n = self.slots.len();
        self.slots = vec![SlotState::Pending; n];
        self.indexes = (0..n).map(|_| None).collect();
        self.results = vec![ColResult::default(); n];
        self.total = 0;
        self.query_active = false;
        self.indexing = true;
        self.indexing_drive = None;
        self.scroll = 0;
        self.sel_col = 0;
        self.sel_row = 0;
        self.hover = None;
        self.hover_chip = None;
        {
            let mut g = self.shared.lock().unwrap();
            for slot in g.iter_mut() {
                *slot = None;
            }
        }
        spawn_indexer(
            self.hwnd,
            self.shared.clone(),
            self.drives.clone(),
            true,
            self.generation,
        );
        self.sync_scrollbar();
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    fn query_text(&self) -> String {
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(self.h_edit, buf.as_mut_ptr(), buf.len() as i32) };
        if n <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..n as usize])
        }
    }

    /// 把后台启动扫描到的新增文件原地并入索引；保留当前选择位置，避免刷新时跳动。
    fn apply_refresh(&mut self, p: RefreshPayload) {
        let k = p.k;
        let Some(ui_arc) = self.indexes[k].take() else {
            return;
        };
        let sh_arc = {
            let mut g = self.shared.lock().unwrap();
            g[k].take()
        };
        drop(sh_arc);
        if ui_arc.len() != p.base_len {
            self.indexes[k] = Some(ui_arc.clone());
            self.shared.lock().unwrap()[k] = Some(ui_arc);
            return;
        }
        match Arc::try_unwrap(ui_arc) {
            Ok(mut idx) => {
                let added = crate::walk::apply_delta(&mut idx, p.delta);
                let arc = Arc::new(idx);
                self.indexes[k] = Some(arc.clone());
                self.shared.lock().unwrap()[k] = Some(arc.clone());
                if added > 0 {
                    let save_arc = arc;
                    std::thread::spawn(move || {
                        let _ = crate::cache::save(&save_arc);
                    });
                }
                let old_col = self.sel_col;
                let old_row = self.sel_row;
                let old_scroll = self.scroll;
                self.refresh_results();
                if old_col < self.results.len()
                    && (self.total == 0 || !self.results[old_col].hits.is_empty())
                {
                    self.sel_col = old_col;
                    let max_row = self.results[self.sel_col].hits.len().saturating_sub(1);
                    self.sel_row = old_row.min(max_row);
                    self.scroll = old_scroll;
                    self.update_scrollbar();
                }
                unsafe {
                    InvalidateRect(self.hwnd, std::ptr::null(), 0);
                }
            }
            Err(arc) => {
                self.indexes[k] = Some(arc.clone());
                self.shared.lock().unwrap()[k] = Some(arc);
            }
        }
    }

    /// 重新执行当前搜索框里的查询
    fn refresh_results(&mut self) {
        let text = self.query_text();
        let q = Query::parse(&text);
        let n = self.slots.len();
        self.results = vec![ColResult::default(); n];
        self.total = 0;
        self.query_ms = 0.0;
        self.query_active = !q.is_empty();
        if self.query_active {
            let t0 = Instant::now();
            for (k, slot) in self.indexes.iter().enumerate() {
                if let Some(idx) = slot {
                    let (hits, total) = query::search_one(idx, &q, PER_COL_CAP);
                    self.total += total;
                    self.results[k] = ColResult { total, hits };
                }
            }
            self.query_ms = t0.elapsed().as_secs_f64() * 1000.0;
        }
        self.scroll = 0;
        self.sel_row = 0;
        self.hover = None;
        self.hover_chip = None;
        self.path_copied = false;
        if self.sel_col >= n {
            self.sel_col = 0;
        }
        // 当前选中的列没有结果时，跳到第一个有结果的列
        if self.total > 0
            && self
                .results
                .get(self.sel_col)
                .map_or(true, |r| r.hits.is_empty())
        {
            if let Some(c) = self.results.iter().position(|r| !r.hits.is_empty()) {
                self.sel_col = c;
            }
        }
        self.sync_scrollbar();
    }

    /// 首页隐藏滚动条，结果页显示；显隐变化会改变客户区宽度，需要重新布局搜索框
    fn sync_scrollbar(&mut self) {
        let want = self.show_columns();
        if want != self.sb_shown {
            self.sb_shown = want;
            unsafe {
                ShowScrollBar(self.hwnd, SB_VERT, if want { 1 } else { 0 });
                let mut rc: RECT = zeroed();
                GetClientRect(self.hwnd, &mut rc);
                self.width = rc.right - rc.left;
                self.height = rc.bottom - rc.top;
            }
            self.layout_edit();
        }
        self.update_scrollbar();
    }

    fn max_rows(&self) -> usize {
        self.results.iter().map(|r| r.hits.len()).max().unwrap_or(0)
    }

    fn update_scrollbar(&mut self) {
        let max_rows = self.max_rows() as i32;
        let vis = self.vis_rows();
        let max_scroll = (max_rows - vis).max(0);
        if self.scroll > max_scroll {
            self.scroll = max_scroll;
        }
        if self.scroll < 0 {
            self.scroll = 0;
        }
        let si = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
            nMin: 0,
            nMax: max_rows.max(1) - 1,
            nPage: vis as u32,
            nPos: self.scroll,
            nTrackPos: 0,
        };
        unsafe {
            SetScrollInfo(self.hwnd, SB_VERT, &si, 1);
        }
    }

    fn on_vscroll(&mut self, wparam: WPARAM) {
        if !self.show_columns() {
            return;
        }
        let code = (wparam & 0xFFFF) as i32;
        let vis = self.vis_rows();
        let cur = self.scroll;
        let new = match code {
            SB_LINEUP => cur - 1,
            SB_LINEDOWN => cur + 1,
            SB_PAGEUP => cur - vis,
            SB_PAGEDOWN => cur + vis,
            SB_THUMBTRACK | SB_THUMBPOSITION => ((wparam >> 16) & 0xFFFF) as i16 as i32,
            SB_TOP => 0,
            SB_BOTTOM => self.max_rows() as i32,
            _ => cur,
        };
        self.scroll = new;
        self.update_scrollbar();
    }

    /// 屏幕坐标落在哪一列（不在列内返回 None，列间留白不算点击）
    fn hit_col(&self, x: i32) -> Option<usize> {
        if self.slots.is_empty() {
            return None;
        }
        let pad = self.pad_x();
        if x < pad {
            return None;
        }
        let (cw, gap) = self.col_geom();
        let rel = x - pad;
        let c = (rel / (cw + gap)) as usize;
        if c >= self.slots.len() {
            return None;
        }
        if rel - c as i32 * (cw + gap) >= cw {
            return None;
        }
        Some(c)
    }

    fn hit_row(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        if !self.show_columns() || y < self.rows_top() || y >= self.rows_bottom() {
            return None;
        }
        let c = self.hit_col(x)?;
        let row = self.scroll + (y - self.rows_top()) / self.row_h();
        if row >= 0 && (row as usize) < self.results[c].hits.len() {
            Some((c, row as usize))
        } else {
            None
        }
    }

    fn chip_rects(&self, hdc: HDC) -> Vec<(i32, i32, i32, i32)> {
        let hl = self.home_layout();
        let chip_h = self.sc(36);
        let gap = self.sc(10);
        unsafe {
            let old = SelectObject(hdc, self.fonts.sub);
            let total: i32 = SAMPLE_QUERIES
                .iter()
                .map(|q| text_w(hdc, q) + self.sc(28))
                .sum::<i32>()
                + gap * (SAMPLE_QUERIES.len() as i32 - 1);
            SelectObject(hdc, old);
            let mut x = ((self.width - total) / 2).max(self.pad_x());
            let mut rects = Vec::with_capacity(SAMPLE_QUERIES.len());
            for q in SAMPLE_QUERIES.iter() {
                let w = text_w(hdc, q) + self.sc(28);
                rects.push((x, hl.chip_y, x + w, hl.chip_y + chip_h));
                x += w + gap;
            }
            rects
        }
    }

    fn chip_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.show_columns() {
            return None;
        }
        let hl = self.home_layout();
        if y < hl.chip_y || y >= hl.chip_y + self.sc(36) {
            return None;
        }
        unsafe {
            let dc = GetDC(self.hwnd);
            if dc == 0 {
                return None;
            }
            let rects = self.chip_rects(dc);
            ReleaseDC(self.hwnd, dc);
            rects
                .iter()
                .position(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b)
        }
    }

    fn on_click(&mut self, lparam: LPARAM, dbl: bool) {
        let x = (lparam & 0xFFFF) as i16 as i32;
        let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
        if self.show_columns() {
            if let Some((col, row)) = self.hit_row(x, y) {
                self.sel_col = col;
                self.sel_row = row;
                self.path_copied = false;
                unsafe {
                    InvalidateRect(self.hwnd, std::ptr::null(), 0);
                }
                if dbl {
                    self.open_selected();
                }
            }
            // 点完结果把焦点还给搜索框，继续打字或按方向键都顺手
            unsafe {
                SetFocus(self.h_edit);
            }
        } else {
            if !dbl {
                if let Some(i) = self.chip_at(x, y) {
                    unsafe {
                        SetWindowTextW(self.h_edit, wide(SAMPLE_QUERIES[i]).as_ptr());
                        SetFocus(self.h_edit);
                    }
                    return;
                }
            }
            unsafe {
                SetFocus(self.h_edit);
            }
        }
    }

    fn on_right_click(&mut self, lparam: LPARAM) {
        if !self.show_columns() {
            return;
        }
        let x = (lparam & 0xFFFF) as i16 as i32;
        let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
        let Some((col, row)) = self.hit_row(x, y) else {
            return;
        };
        if self.sel_col != col || self.sel_row != row {
            self.sel_col = col;
            self.sel_row = row;
            self.path_copied = false;
            unsafe {
                InvalidateRect(self.hwnd, std::ptr::null(), 0);
            }
        }
        unsafe {
            self.show_context_menu(x, y);
        }
    }

    unsafe fn show_context_menu(&mut self, x: i32, y: i32) {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }
        let m_open = wide("打开文件");
        let m_locate = wide("在资源管理器中定位");
        let m_copy = wide("复制完整路径");
        AppendMenuW(menu, MF_STRING, ID_MENU_OPEN, m_open.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_MENU_LOCATE, m_locate.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_MENU_COPY_PATH, m_copy.as_ptr());

        let mut pt = POINT { x, y };
        ClientToScreen(self.hwnd, &mut pt);
        SetForegroundWindow(self.hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            self.hwnd,
            std::ptr::null(),
        );
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);

        match cmd as usize {
            ID_MENU_OPEN => self.open_selected(),
            ID_MENU_LOCATE => self.locate_selected(),
            ID_MENU_COPY_PATH => self.copy_selected_path(),
            _ => {}
        }
        SetFocus(self.h_edit);
    }

    fn nav(&mut self, code: i32) {
        let n = self.slots.len();
        if n == 0 || !self.show_columns() {
            return;
        }
        self.path_copied = false;
        match code {
            1 => {
                // 下
                if self.sel_row + 1 < self.results[self.sel_col].hits.len() {
                    self.sel_row += 1;
                }
            }
            -1 => {
                // 上
                if self.sel_row > 0 {
                    self.sel_row -= 1;
                }
            }
            2 => {
                // 左列
                self.sel_col = self.sel_col.saturating_sub(1);
                self.clamp_sel_row();
            }
            3 => {
                // 右列
                if self.sel_col + 1 < n {
                    self.sel_col += 1;
                }
                self.clamp_sel_row();
            }
            _ => return,
        }
        // 保证选中行可见
        let vis = self.vis_rows();
        if self.sel_row as i32 >= self.scroll + vis {
            self.scroll = self.sel_row as i32 - vis + 1;
        }
        if (self.sel_row as i32) < self.scroll {
            self.scroll = self.sel_row as i32;
        }
        self.update_scrollbar();
    }

    fn clamp_sel_row(&mut self) {
        let len = self.results[self.sel_col].hits.len();
        if len == 0 {
            self.sel_row = 0;
        } else if self.sel_row >= len {
            self.sel_row = len - 1;
        }
    }

    fn selected_path(&self) -> Option<String> {
        let col = self.results.get(self.sel_col)?;
        let &entry = col.hits.get(self.sel_row)?;
        let idx = self.indexes.get(self.sel_col)?.as_ref()?;
        Some(idx.path_of(entry as usize))
    }

    fn open_selected(&self) {
        if let Some(path) = self.selected_path() {
            unsafe {
                let op = wide("open");
                let file = wide(&path);
                ShellExecuteW(0, op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
            }
        }
    }

    /// 在资源管理器中定位选中项（选中文件/文件夹，而不是直接打开它）
    fn locate_selected(&self) {
        if let Some(path) = self.selected_path() {
            unsafe {
                let op = wide("open");
                let explorer = wide("explorer.exe");
                let params = wide(&format!("/select,\"{}\"", path));
                ShellExecuteW(
                    0,
                    op.as_ptr(),
                    explorer.as_ptr(),
                    params.as_ptr(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
    }

    /// 把选中项的完整路径写入 Windows 剪贴板
    fn copy_selected_path(&mut self) {
        let Some(path) = self.selected_path() else {
            return;
        };
        self.path_copied = copy_to_clipboard(self.hwnd, &path);
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    // -------------------- 绘制 --------------------

    fn on_paint(&self) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let w = self.width;
            let h = self.height;
            if w > 0 && h > 0 {
                // 双缓冲，避免闪烁
                let mdc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, w, h);
                let old_bmp = SelectObject(mdc, bmp);
                self.draw(mdc);
                BitBlt(hdc, 0, 0, w, h, mdc, 0, 0, SRCCOPY);
                SelectObject(mdc, old_bmp);
                DeleteObject(bmp);
                DeleteDC(mdc);
            }
            EndPaint(self.hwnd, &ps);
        }
    }

    unsafe fn draw(&self, hdc: HDC) {
        let w = self.width;
        let h = self.height;
        SetBkMode(hdc, TRANSPARENT);

        // 暖白画布
        self.fill(hdc, 0, 0, w, h, self.br_bg);

        self.draw_search_card(hdc);
        if self.show_columns() {
            self.draw_columns(hdc);
        } else {
            self.draw_home(hdc);
        }
        self.draw_footer(hdc);
    }

    /// 顶部悬浮搜索卡片：SwiftUI 搜索框质感 —— 白底圆角、聚焦蓝描边 + 柔和光环、灰色放大镜与 F5 胶囊
    unsafe fn draw_search_card(&self, hdc: HDC) {
        let (cx0, cy0, cx1, cy1) = self.search_card_rect();
        let card_h = cy1 - cy0;
        let radius = self.sc(14);
        let pen = if self.search_focused { self.pen_accent } else { self.pen_hair };

        // 轻投影
        self.round_box(
            hdc,
            cx0,
            cy0 + self.sc(2),
            cx1,
            cy1 + self.sc(2),
            radius,
            self.br_shadow,
            self.pen_null,
        );
        // 聚焦光环（SwiftUI focus ring 的柔和蓝晕）
        if self.search_focused {
            let halo = self.sc(4);
            self.round_box(
                hdc,
                cx0 - halo,
                cy0 - halo,
                cx1 + halo,
                cy1 + halo,
                radius + halo,
                self.br_accent_soft,
                self.pen_null,
            );
        }
        self.round_box(hdc, cx0, cy0, cx1, cy1, radius, self.br_card, pen);

        // 放大镜图标（灰色，保持搜索框克制）
        let icx = cx0 + self.sc(26);
        let icy = cy0 + card_h / 2;
        self.draw_magnifier(hdc, icx, icy, self.sc(8), self.pen_muted);

        // 右侧 F5 重建胶囊（Apple 灰色填充胶囊按钮）
        SelectObject(hdc, self.fonts.hint);
        let label = "F5 重建";
        let pw = text_w(hdc, label) + self.sc(24);
        let ph = self.sc(28);
        let px1 = cx1 - self.sc(12);
        let px0 = px1 - pw;
        let py0 = cy0 + (card_h - ph) / 2;
        self.round_box(hdc, px0, py0, px1, py0 + ph, ph / 2, self.br_fill, self.pen_null);
        SetTextColor(hdc, C_MUTED);
        let mut rc_p = RECT { left: px0, top: py0, right: px1, bottom: py0 + ph };
        draw_text(hdc, label, &mut rc_p, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    }

    /// 结果区：每个盘一张独立的圆角卡片，按盘分列
    unsafe fn draw_columns(&self, hdc: HDC) {
        let card_top = self.card_top();
        let card_bottom = self.card_bottom();
        let header_h = self.header_h();
        let rows_top = self.rows_top();
        let row_h = self.row_h();
        let (cw, _gap) = self.col_geom();
        let vis = self.vis_rows();
        let inset = self.sc(ROW_INSET);
        let card_inset = self.sc(CARD_INSET);

        for c in 0..self.slots.len() {
            let x0 = self.col_x(c);
            let x1 = x0 + cw;
            let active = c == self.sel_col;
            let idx_opt = self.indexes[c].as_ref();
            let ready = self.slots[c] == SlotState::Ready;

            // 卡片底：轻投影 + 白卡；当前列系统蓝描边，其余细分隔线
            self.round_box(
                hdc,
                x0,
                card_top + self.sc(2),
                x1,
                card_bottom + self.sc(2),
                self.sc(16),
                self.br_shadow,
                self.pen_null,
            );
            self.round_box(
                hdc,
                x0,
                card_top,
                x1,
                card_bottom,
                self.sc(16),
                self.br_card,
                if active { self.pen_accent } else { self.pen_hair },
            );

            // 盘符圆角徽标（SwiftUI 圆角方块图标）
            let bs = self.sc(36);
            let bx = x0 + self.sc(14);
            let by = card_top + (header_h - bs) / 2;
            self.round_box(
                hdc,
                bx,
                by,
                bx + bs,
                by + bs,
                self.sc(10),
                if active { self.br_accent } else { self.br_pill },
                self.pen_null,
            );
            SelectObject(hdc, self.fonts.drive);
            SetTextColor(hdc, if active { C_CARD } else { C_INK });
            let mut rc_b = RECT { left: bx, top: by, right: bx + bs, bottom: by + bs };
            draw_text(
                hdc,
                &self.drives[c],
                &mut rc_b,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // 命中数胶囊（右对齐）
            let count_text = match self.slots[c] {
                SlotState::Pending => "等待".to_string(),
                SlotState::Indexing => "索引中…".to_string(),
                SlotState::Ready => format!("{} 项", commas(self.results[c].total)),
            };
            SelectObject(hdc, self.fonts.count);
            let cw_text = text_w(hdc, &count_text);
            let ph = self.sc(26);
            let pw = cw_text + self.sc(16);
            let px1 = x1 - self.sc(12);
            let px0 = (px1 - pw).max(bx + bs + self.sc(44));
            let py0 = card_top + (header_h - ph) / 2;
            self.round_box(hdc, px0, py0, px1, py0 + ph, ph / 2, self.br_pill, self.pen_null);
            SetTextColor(hdc, if ready { C_MUTED } else { C_FAINT });
            let mut rc_c = RECT { left: px0, top: py0, right: px1, bottom: py0 + ph };
            draw_text(
                hdc,
                &count_text,
                &mut rc_c,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );

            // 卷标：放在徽标和计数胶囊之间
            if let Some(Some(label)) = self.labels.get(c) {
                if !label.is_empty() {
                    SelectObject(hdc, self.fonts.label);
                    SetTextColor(hdc, if ready { C_MUTED } else { C_FAINT });
                    let lx = bx + bs + self.sc(10);
                    let rx = px0 - self.sc(8);
                    if rx > lx + self.sc(16) {
                        let mut rc_label = RECT {
                            left: lx,
                            top: card_top + self.sc(14),
                            right: rx,
                            bottom: card_top + self.sc(14) + self.sc(30),
                        };
                        draw_text(
                            hdc,
                            label,
                            &mut rc_label,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                        );
                    }
                }
            }

            // 表头下方细分隔线
            self.fill(
                hdc,
                x0 + self.sc(12),
                rows_top - self.sc(6),
                cw - self.sc(24),
                1,
                self.br_sep,
            );

            // 数据行
            let hits = &self.results[c].hits;
            if let Some(idx) = idx_opt {
                let rx0 = x0 + card_inset;
                let rx1 = x1 - card_inset;
                for r in 0..vis {
                    let pos = self.scroll + r;
                    if pos < 0 || pos as usize >= hits.len() {
                        break;
                    }
                    let y0 = rows_top + r * row_h;
                    let is_sel = active && pos as usize == self.sel_row;
                    let is_hover = self.hover == Some((c, pos as usize));
                    if is_sel {
                        // SwiftUI 列表选中样式：系统蓝圆角胶囊 + 白色文字
                        self.round_box(
                            hdc,
                            rx0,
                            y0 + self.sc(2),
                            rx1,
                            y0 + row_h - self.sc(2),
                            self.sc(8),
                            self.br_accent,
                            self.pen_null,
                        );
                    } else if is_hover {
                        self.round_box(
                            hdc,
                            rx0,
                            y0 + self.sc(2),
                            rx1,
                            y0 + row_h - self.sc(2),
                            self.sc(8),
                            self.br_hover,
                            self.pen_null,
                        );
                    }

                    let path = idx.path_of(hits[pos as usize] as usize);
                    self.draw_row(
                        hdc,
                        &path,
                        rx0 + inset,
                        y0,
                        (rx1 - rx0) - 2 * inset,
                        row_h,
                        is_sel,
                    );
                }
            }
        }
    }

    fn empty_copy(&self) -> (&'static str, &'static str) {
        if !self.query_active {
            (
                "输入文件名，立即搜索",
                "支持 *.rs、ext:png is:dir、-ext:tmp · 按 F5 重建索引",
            )
        } else {
            let any_ready = self.slots.iter().any(|s| *s == SlotState::Ready);
            if !any_ready || self.indexing {
                ("正在建立索引…", "已建缓存的盘会立即出现结果，其余盘就绪后自动刷新")
            } else {
                ("没有找到匹配项", "换个关键词，或点下面的示例重新搜索")
            }
        }
    }

    /// 首页 / 无结果状态：SwiftUI 风格居中欢迎区（App 图标 + 大标题 + 说明 + 示例胶囊 + 磁盘状态卡片）
    unsafe fn draw_home(&self, hdc: HDC) {
        let w = self.width;
        let pad = self.pad_x();
        let hl = self.home_layout();
        let (title, sub) = self.empty_copy();

        // App 图标：直接绘制与任务栏 / 安装向导一致的自定义嵌入图标
        let d = self.sc(76);
        let cx = w / 2;
        DrawIconEx(
            hdc,
            cx - d / 2,
            hl.icon_y,
            self.h_icon_home,
            d,
            d,
            0,
            0,              // 不做闪烁双缓冲，保证 32bpp 透明圆角正确混合
            3,              // DI_NORMAL
        );

        // 大标题（SwiftUI .largeTitle 层级）
        SelectObject(hdc, self.fonts.title);
        SetTextColor(hdc, C_INK);
        let title_h = self.sc(42);
        let mut rc_t = RECT { left: pad, top: hl.title_y, right: w - pad, bottom: hl.title_y + title_h };
        draw_text(
            hdc,
            title,
            &mut rc_t,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );

        // 次级说明（.subheadline，secondaryLabel）
        SelectObject(hdc, self.fonts.sub);
        SetTextColor(hdc, C_MUTED);
        let sub_h = self.sc(24);
        let mut rc_s = RECT { left: pad, top: hl.sub_y, right: w - pad, bottom: hl.sub_y + sub_h };
        draw_text(
            hdc,
            sub,
            &mut rc_s,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );

        // 示例查询胶囊：白底细边，悬停时蓝染 + 系统蓝文字（SwiftUI .buttonStyle(.bordered))
        SelectObject(hdc, self.fonts.sub);
        let chip_h = self.sc(36);
        let rects = self.chip_rects(hdc);
        for (i, q) in SAMPLE_QUERIES.iter().enumerate() {
            let (l, t, r, _b) = rects[i];
            let hot = self.hover_chip == Some(i);
            self.round_box(
                hdc,
                l,
                t,
                r,
                t + chip_h,
                chip_h / 2,
                if hot { self.br_accent_soft } else { self.br_card },
                if hot { self.pen_accent } else { self.pen_hair },
            );
            SetTextColor(hdc, if hot { C_ACCENT } else { C_INK });
            let mut rc = RECT { left: l, top: t, right: r, bottom: t + chip_h };
            draw_text(hdc, q, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }

        // 各盘状态卡片（SwiftUI inset grouped 小卡片：白底圆角 + 轻投影 + 语义状态点）
        let n = self.slots.len();
        if n == 0 {
            return;
        }
        let gap = self.sc(10);
        let avail = w - 2 * pad;
        let pw = ((avail - gap * (n as i32 - 1)) / n as i32).clamp(self.sc(108), self.sc(230));
        let total = n as i32 * pw + gap * (n as i32 - 1);
        let mut x = ((w - total) / 2).max(pad);
        let ph = self.sc(48);
        let radius = self.sc(14);
        for c in 0..n {
            let ready = self.slots[c] == SlotState::Ready;
            let indexing = self.slots[c] == SlotState::Indexing;
            self.round_box(
                hdc,
                x,
                hl.pill_y + self.sc(2),
                x + pw,
                hl.pill_y + ph + self.sc(2),
                radius,
                self.br_shadow,
                self.pen_null,
            );
            self.round_box(hdc, x, hl.pill_y, x + pw, hl.pill_y + ph, radius, self.br_card, self.pen_hair);

            // 状态点：系统绿就绪 / 系统橙索引中 / 灰色等待
            let dot = self.sc(8);
            let dx = x + self.sc(16);
            let dy = hl.pill_y + (ph - dot) / 2;
            let dot_brush = if indexing {
                self.br_warn
            } else if ready {
                self.br_ok
            } else {
                self.br_hair
            };
            self.round_box(hdc, dx, dy, dx + dot, dy + dot, dot / 2, dot_brush, self.pen_null);

            // 盘符
            SelectObject(hdc, self.fonts.name);
            SetTextColor(hdc, C_INK);
            let drive = &self.drives[c];
            let dw = text_w(hdc, drive);
            let tx = dx + dot + self.sc(9);
            let mut rc_d = RECT { left: tx, top: hl.pill_y, right: tx + dw + self.sc(4), bottom: hl.pill_y + ph };
            draw_text(hdc, drive, &mut rc_d, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

            // 状态文字
            let status = match self.slots[c] {
                SlotState::Pending => "等待".to_string(),
                SlotState::Indexing => "索引中…".to_string(),
                SlotState::Ready => {
                    let cnt = self.indexes[c].as_ref().map(|i| i.len().saturating_sub(1)).unwrap_or(0);
                    format!("已就绪 · {} 项", commas(cnt))
                }
            };
            SelectObject(hdc, self.fonts.count);
            SetTextColor(hdc, if ready { C_MUTED } else { C_FAINT });
            let sx = tx + dw + self.sc(10);
            let rx = x + pw - self.sc(14);
            if rx > sx + self.sc(8) {
                let mut rc_st = RECT { left: sx, top: hl.pill_y, right: rx, bottom: hl.pill_y + ph };
                draw_text(
                    hdc,
                    &status,
                    &mut rc_st,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
            }
            x += pw + gap;
        }
    }

    /// 底部状态栏：macOS 风格状态栏材质底 + 状态点 + 状态文字 + 快捷键键帽 + 选中项完整路径
    unsafe fn draw_footer(&self, hdc: HDC) {
        let w = self.width;
        let pad = self.pad_x();
        let fh = self.footer_h();
        let row_h = self.sc(FOOTER_TOP_H);
        let sy = self.height - fh;

        // 状态栏底色与顶部分隔线
        self.fill(hdc, 0, sy, w, fh, self.br_footer);
        self.fill(hdc, 0, sy, w, 1, self.br_sep);

        let ready_cnt = self.slots.iter().filter(|s| **s == SlotState::Ready).count();
        let total_indexed: usize = self.indexes.iter().filter_map(|o| o.as_ref()).map(|i| i.len()).sum();
        let left = if self.indexing {
            let cur = self
                .indexing_drive
                .map(|k| format!("{} 目录遍历中", self.drives[k]))
                .unwrap_or_else(|| "准备中".to_string());
            format!("正在建立索引 · {} · 已就绪 {}/{} 个盘", cur, ready_cnt, self.slots.len())
        } else if self.query_active {
            format!("{} 项 · {:.1} ms · {} 个盘", commas(self.total), self.query_ms, ready_cnt)
        } else {
            format!("索引就绪 · {} 个盘 · {} 项", ready_cnt, commas(total_indexed))
        };

        // 状态点：索引中系统橙，就绪系统绿
        let dot = self.sc(8);
        let dx = pad + self.sc(2);
        let dy = sy + (row_h - dot) / 2;
        let dot_brush = if self.indexing { self.br_warn } else { self.br_ok };
        self.round_box(hdc, dx, dy, dx + dot, dy + dot, dot / 2, dot_brush, self.pen_null);

        // 左侧状态文字
        SelectObject(hdc, self.fonts.foot);
        let status_w = text_w(hdc, &left);
        let status_x = dx + dot + self.sc(10);
        let left_limit = status_x + status_w + self.sc(24);
        SetTextColor(hdc, if self.indexing { C_MUTED } else { C_INK });
        let mut rc_left = RECT {
            left: status_x,
            top: sy,
            right: w - pad,
            bottom: sy + row_h,
        };
        draw_text(
            hdc,
            &left,
            &mut rc_left,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );

        // 右侧键帽提示（从右往左排，放不下就少放几个）
        let hints: [(&str, &str); 5] = [
            ("↑↓", "选择"),
            ("←→", "换列"),
            ("Enter", "打开"),
            ("右键", "菜单"),
            ("Esc", "清空"),
        ];
        SelectObject(hdc, self.fonts.hint);
        let item_gap = self.sc(16);
        let key_h = self.sc(22);
        let mut cursor = w - pad;
        for &(key, cap) in hints.iter().rev() {
            let key_w = text_w(hdc, key) + self.sc(12);
            let cap_w = text_w(hdc, cap);
            let item_w = key_w + self.sc(5) + cap_w;
            let start = cursor - item_w;
            if start < left_limit {
                break;
            }
            let ky0 = sy + (row_h - key_h) / 2;
            self.round_box(hdc, start, ky0, start + key_w, ky0 + key_h, self.sc(6), self.br_card, self.pen_hair);
            SetTextColor(hdc, C_MUTED);
            let mut rc_k = RECT { left: start, top: ky0, right: start + key_w, bottom: ky0 + key_h };
            draw_text(hdc, key, &mut rc_k, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SetTextColor(hdc, C_FAINT);
            let mut rc_cap = RECT {
                left: start + key_w + self.sc(5),
                top: ky0,
                right: start + item_w,
                bottom: ky0 + key_h,
            };
            draw_text(hdc, cap, &mut rc_cap, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            cursor = start - item_gap;
        }

        // 底部完整路径行：选中结果后显示「完整路径」，复制成功后标签短暂变绿提示
        let path_top = sy + row_h;
        self.fill(hdc, pad, path_top, (w - pad * 2).max(0), self.sc(1).max(1), self.br_sep);
        let selected = self.selected_path();
        let copied = self.path_copied && selected.is_some();
        let label = if copied { "已复制完整路径" } else { "完整路径" };
        let px = pad + self.sc(2);
        SelectObject(hdc, self.fonts.hint);
        SetTextColor(hdc, if copied { C_OK } else { C_FAINT });
        let lw = text_w(hdc, label);
        let mut rc_label = RECT {
            left: px,
            top: path_top,
            right: px + lw + self.sc(4),
            bottom: sy + fh,
        };
        draw_text(hdc, label, &mut rc_label, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        let text_left = px + lw + self.sc(10);
        SelectObject(hdc, self.fonts.foot);
        let mut rc_path = RECT {
            left: text_left,
            top: path_top,
            right: w - pad,
            bottom: sy + fh,
        };
        if let Some(path) = selected.as_deref() {
            SetTextColor(hdc, C_INK);
            draw_text(
                hdc,
                path,
                &mut rc_path,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_PATH_ELLIPSIS,
            );
        } else {
            SetTextColor(hdc, C_FAINT);
            draw_text(
                hdc,
                "选中结果后显示完整路径 · 右键可打开文件、定位或复制路径",
                &mut rc_path,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }
    }

    /// 一行结果分两行显示：第一行文件名（主文字加粗），第二行所在目录完整路径（次要灰色，超长时中间省略保留盘符和尾部目录）；选中时在系统蓝胶囊上反白
    unsafe fn draw_row(&self, hdc: HDC, path: &str, left: i32, y0: i32, avail: i32, row_h: i32, is_sel: bool) {
        let (parent, name) = match path.rfind('\\') {
            Some(i) if i + 1 < path.len() => (&path[..=i], &path[i + 1..]),
            _ => ("", path),
        };
        let strong = if is_sel { C_CARD } else { C_INK };
        let muted = if is_sel { C_ON_ACCENT_MUTED } else { C_MUTED };
        let v_flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        let right = left + avail + self.sc(2);
        let mid = y0 + row_h / 2;

        // 第一行：文件名；放不下时保留开头并加省略号（不挤掉第二行的目录路径）
        SelectObject(hdc, self.fonts.name);
        SetTextColor(hdc, strong);
        let mut rc_name = RECT {
            left,
            top: y0 + self.sc(1),
            right,
            bottom: mid + self.sc(2),
        };
        draw_text(hdc, name, &mut rc_name, DT_LEFT | DT_END_ELLIPSIS | v_flags);

        // 第二行：所在目录路径；DT_PATH_ELLIPSIS 会省略中间部分，保留盘符与最后几级目录
        if !parent.is_empty() {
            SelectObject(hdc, self.fonts.row);
            SetTextColor(hdc, muted);
            let mut rc_parent = RECT {
                left,
                top: mid - self.sc(1),
                right,
                bottom: y0 + row_h - self.sc(1),
            };
            draw_text(hdc, parent, &mut rc_parent, DT_LEFT | DT_PATH_ELLIPSIS | v_flags);
        }
    }

    /// 画放大镜图标：圆环 + 右下斜柄
    unsafe fn draw_magnifier(&self, hdc: HDC, cx: i32, cy: i32, r: i32, pen: HPEN) {
        let old_pen = SelectObject(hdc, pen);
        let old_br = SelectObject(hdc, GetStockObject(NULL_BRUSH_STOCK));
        Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
        let off = r * 7 / 10;
        let end = off + r / 2;
        MoveToEx(hdc, cx + off, cy + off, std::ptr::null_mut());
        LineTo(hdc, cx + end, cy + end);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_br);
    }

    /// 圆角矩形：同时填充与描边（pen_null 表示无描边）
    unsafe fn round_box(&self, hdc: HDC, x0: i32, y0: i32, x1: i32, y1: i32, radius: i32, brush: HBRUSH, pen: HPEN) {
        let old_pen = SelectObject(hdc, pen);
        let old_br = SelectObject(hdc, brush);
        RoundRect(hdc, x0, y0, x1, y1, radius * 2, radius * 2);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_br);
    }

    unsafe fn fill(&self, hdc: HDC, x: i32, y: i32, w: i32, h: i32, brush: HBRUSH) {
        let rc = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        FillRect(hdc, &rc, brush);
    }
}

/// 把文本写入 Windows 剪贴板（CF_UNICODETEXT）
fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let w = wide(text);
    let bytes = w.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let mut ok = false;
        if h != 0 {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(h);
                if SetClipboardData(CF_UNICODETEXT, h) != 0 {
                    // 成功后 h 归系统所有，不能 GlobalFree
                    ok = true;
                }
            }
            if !ok {
                GlobalFree(h);
            }
        }
        CloseClipboard();
        ok
    }
}

/// 当前已选进 HDC 的字体下，一段文字的像素宽度
unsafe fn text_w(hdc: HDC, s: &str) -> i32 {
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut sz = SIZE::default();
    if w.is_empty() {
        return 0;
    }
    GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut sz);
    sz.cx
}

unsafe fn draw_text(hdc: HDC, s: &str, rc: &mut RECT, flags: u32) {
    let w: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(hdc, w.as_ptr(), w.len() as i32, rc, flags);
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