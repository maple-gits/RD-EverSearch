//! 原生 Win32 图形界面（零第三方依赖）。
//!
//! 设计方向来自 taste-skill 的「directory」工作区：
//! 纸面底色 + 墨色文字，一个朱红信号色只用于焦点与当前列；
//! 表头先写盘符（大号）再写卷标（小号灰字），计数右对齐；
//! 每行把文件名（墨色加粗）和所在目录（灰字）分层显示；
//! 选中行是墨色圆角块反白字，不再用蓝底和斑马纹。
//!
//! 布局：顶部大号搜索框（原生 EDIT，支持输入法）+ 中间按盘分列的结果区 + 底部状态栏。
//! 纯 FFI 调用 user32 / gdi32 / kernel32 / shell32，不链接任何运行时库，单个 exe 只有几百 KB。
#![allow(non_snake_case)]

use crate::index::Index;
use crate::query::{self, Query};
use crate::sys::wide;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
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
    fn SetScrollInfo(hWnd: HWND, nBar: i32, lpsi: *const SCROLLINFO, redraw: i32) -> i32;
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

const EN_CHANGE: u32 = 0x0300;
const EM_SETCUEBANNER: u32 = 0x1501;
const ID_EDIT: i32 = 101;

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
const DT_RIGHT: u32 = 0x2;
const DT_CENTER: u32 = 0x1;
const DT_VCENTER: u32 = 0x4;
const DT_SINGLELINE: u32 = 0x20;
const DT_NOPREFIX: u32 = 0x800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const PS_NULL: i32 = 5;
const LOGPIXELSX: i32 = 88;
const TME_LEAVE: u32 = 0x2;

const WM_SETFONT: u32 = 0x0030;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}
// 纸面、墨色、暖灰、细线、朱红信号色
const C_PAPER: u32 = rgb(251, 250, 247);
const C_INK: u32 = rgb(24, 25, 28);
const C_MUTED: u32 = rgb(108, 106, 100);
const C_FAINT: u32 = rgb(160, 156, 148);
const C_HAIR: u32 = rgb(231, 227, 218);
const C_ACCENT: u32 = rgb(192, 73, 43);
const C_HOVER: u32 = rgb(242, 239, 232);
const C_ON_INK_MUTED: u32 = rgb(178, 174, 165);

// 100% DPI 下的基准尺寸，实际按 DPI 缩放
const WINDOW_W: i32 = 1180;
const WINDOW_H: i32 = 720;
const PAD_X: i32 = 28;
const SEARCH_H: i32 = 72;
const HEADER_H: i32 = 54;
const ROW_H: i32 = 30;
const FOOTER_H: i32 = 40;
const COL_GAP: i32 = 28;
const MIN_COL_W: i32 = 160;
const ROW_INSET: i32 = 10;
const PER_COL_CAP: usize = 1000;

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

struct App {
    hwnd: HWND,
    h_edit: HWND,
    scale: i32,
    drives: Vec<String>,
    labels: Vec<Option<String>>,
    slots: Vec<SlotState>,
    indexes: Vec<Option<Arc<Index>>>,
    shared: Arc<Mutex<Vec<Option<Arc<Index>>>>>,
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
    tracking: bool,
    search_focused: bool,
    width: i32,
    height: i32,
    fonts: Fonts,
    br_bg: HBRUSH,
    br_ink: HBRUSH,
    br_hair: HBRUSH,
    br_accent: HBRUSH,
    br_hover: HBRUSH,
    pen_null: HPEN,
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
        5,
        0,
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
        let icon = LoadIconW(0, 32512 as *const u16); // IDI_APPLICATION
        let class_name = wide("RDEverSearchMainWindowClass");
        let bg_brush = CreateSolidBrush(C_PAPER);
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

        // 字体：Segoe UI Variable（Win11 自带可变字体），中文由 GDI 自动回退到微软雅黑
        let fonts = Fonts {
            search: mk_font(FACE_DISPLAY, sc(24), 600),
            drive: mk_font(FACE_DISPLAY, sc(21), 700),
            title: mk_font(FACE_DISPLAY, sc(24), 700),
            name: mk_font(FACE_TEXT, sc(15), 700),
            row: mk_font(FACE_TEXT, sc(15), 400),
            count: mk_font(FACE_TEXT, sc(14), 400),
            label: mk_font(FACE_TEXT, sc(13), 400),
            sub: mk_font(FACE_TEXT, sc(14), 400),
            foot: mk_font(FACE_TEXT, sc(14), 400),
            hint: mk_font(FACE_TEXT, sc(13), 400),
        };

        // 搜索框（无边框的原生 EDIT，中文输入法可用；底色与纸面一致）
        let edit_cls = wide("EDIT");
        let h_edit = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL | WS_TABSTOP,
            0,
            0,
            sc(400),
            sc(36),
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
            scale,
            drives: drives.clone(),
            labels,
            slots: vec![SlotState::Pending; n],
            indexes: (0..n).map(|_| None).collect(),
            shared: shared.clone(),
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
            tracking: false,
            search_focused: true,
            width: 0,
            height: 0,
            fonts,
            br_bg: CreateSolidBrush(C_PAPER),
            br_ink: CreateSolidBrush(C_INK),
            br_hair: CreateSolidBrush(C_HAIR),
            br_accent: CreateSolidBrush(C_ACCENT),
            br_hover: CreateSolidBrush(C_HOVER),
            pen_null: CreatePen(PS_NULL, 0, 0),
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
        app_ref.update_scrollbar();

        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        // 从终端启动时把窗口提到最前，避免用户只看到终端
        SetForegroundWindow(hwnd);
        BringWindowToTop(hwnd);
        SetFocus(h_edit);

        // 后台线程按盘建索引（先查缓存，缓存未命中才扫盘）
        spawn_indexer(hwnd, shared, drives, false);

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
            SetBkColor(hdc, C_PAPER);
            app.br_bg as LRESULT
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == ID_EDIT && code == EN_CHANGE {
                app.refresh_results();
                app.update_scrollbar();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_VSCROLL => {
            app.on_vscroll(wparam);
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
            let step = if delta == 0 { 0 } else { (delta / 120) * 3 };
            app.scroll -= step;
            app.update_scrollbar();
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hv = app.hit_row(x, y);
            if hv != app.hover {
                app.hover = hv;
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
            if app.hover.is_some() {
                app.hover = None;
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
            app.update_scrollbar();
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

    fn search_h(&self) -> i32 {
        self.sc(SEARCH_H)
    }
    fn header_h(&self) -> i32 {
        self.sc(HEADER_H)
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
        self.search_h() + self.header_h()
    }
    fn rows_bottom(&self) -> i32 {
        self.height - self.footer_h()
    }
    fn vis_rows(&self) -> i32 {
        ((self.rows_bottom() - self.rows_top()) / self.row_h()).max(1)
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

    fn layout_edit(&self) {
        let pad = self.pad_x();
        let h = self.sc(38);
        let y = (self.search_h() - h) / 2 + self.sc(1);
        unsafe {
            MoveWindow(self.h_edit, pad, y, (self.width - 2 * pad).max(80), h, 1);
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
            for b in [self.br_bg, self.br_ink, self.br_hair, self.br_accent, self.br_hover] {
                DeleteObject(b);
            }
            DeleteObject(self.pen_null);
        }
    }

    fn rebuild(&mut self) {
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
        {
            let mut g = self.shared.lock().unwrap();
            for slot in g.iter_mut() {
                *slot = None;
            }
        }
        spawn_indexer(self.hwnd, self.shared.clone(), self.drives.clone(), true);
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
        if y < self.rows_top() || y >= self.rows_bottom() {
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

    fn on_click(&mut self, lparam: LPARAM, dbl: bool) {
        let x = (lparam & 0xFFFF) as i16 as i32;
        let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
        if let Some((col, row)) = self.hit_row(x, y) {
            self.sel_col = col;
            self.sel_row = row;
            unsafe {
                InvalidateRect(self.hwnd, std::ptr::null(), 0);
            }
            if dbl {
                self.open_selected();
            }
        }
    }

    fn nav(&mut self, code: i32) {
        let n = self.slots.len();
        if n == 0 {
            return;
        }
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

        // 纸面底色
        self.fill(hdc, 0, 0, w, h, self.br_bg);

        let pad = self.pad_x();
        let search_h = self.search_h();
        let rows_top = self.rows_top();
        let rows_bottom = self.rows_bottom();
        let row_h = self.row_h();
        let (cw, _gap) = self.col_geom();
        let vis = self.vis_rows();
        let inset = self.sc(ROW_INSET);

        // ---------- 搜索区下划线：焦点时朱红 2px，失焦时细线 ----------
        if self.search_focused {
            self.fill(hdc, pad, search_h - self.sc(2), w - 2 * pad, self.sc(2).max(1), self.br_accent);
        } else {
            self.fill(hdc, pad, search_h - 1, w - 2 * pad, 1, self.br_hair);
        }

        // ---------- 各盘列 ----------
        for c in 0..self.slots.len() {
            let x0 = self.col_x(c);
            let x1 = x0 + cw;
            let active = c == self.sel_col;
            let idx_opt = self.indexes[c].as_ref();
            let ready = self.slots[c] == SlotState::Ready;

            // 表头：盘符（大号）+ 卷标（小号灰字），计数右对齐
            let (drive_text, count_text) = match self.slots[c] {
                SlotState::Pending => (self.drives[c].clone(), "等待".to_string()),
                SlotState::Indexing => (self.drives[c].clone(), "索引中…".to_string()),
                SlotState::Ready => {
                    let cnt = if self.query_active {
                        self.results[c].total
                    } else {
                        idx_opt.map(|i| i.len().saturating_sub(1)).unwrap_or(0)
                    };
                    (self.drives[c].clone(), format!("{} 项", commas(cnt)))
                }
            };
            let drive_color = if !ready {
                C_FAINT
            } else if active {
                C_ACCENT
            } else {
                C_INK
            };

            SelectObject(hdc, self.fonts.count);
            let count_w = text_w(hdc, &count_text);
            SetTextColor(hdc, if ready { C_INK } else { C_FAINT });
            let mut rc_count = RECT {
                left: x0,
                top: search_h + self.sc(16),
                right: x1,
                bottom: search_h + self.sc(16) + self.sc(24),
            };
            draw_text(
                hdc,
                &count_text,
                &mut rc_count,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );

            SelectObject(hdc, self.fonts.drive);
            let dw = text_w(hdc, &drive_text);
            SetTextColor(hdc, drive_color);
            let mut rc_drive = RECT {
                left: x0,
                top: search_h + self.sc(12),
                right: x1,
                bottom: search_h + self.sc(12) + self.sc(30),
            };
            draw_text(hdc, &drive_text, &mut rc_drive, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

            if let Some(Some(label)) = self.labels.get(c) {
                SelectObject(hdc, self.fonts.label);
                SetTextColor(hdc, if ready { C_MUTED } else { C_FAINT });
                let lx = x0 + dw + self.sc(8);
                let rx = (x1 - count_w - self.sc(10)).max(lx);
                if rx > lx + self.sc(12) {
                    let mut rc_label = RECT {
                        left: lx,
                        top: search_h + self.sc(19),
                        right: rx,
                        bottom: search_h + self.sc(19) + self.sc(18),
                    };
                    draw_text(
                        hdc,
                        label,
                        &mut rc_label,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                }
            }

            // 表头底线：当前列朱红 2px，其余细线 1px
            if active {
                self.fill(hdc, x0, rows_top - self.sc(2), cw, self.sc(2).max(1), self.br_accent);
            } else {
                self.fill(hdc, x0, rows_top - 1, cw, 1, self.br_hair);
            }

            // 数据行
            let hits = &self.results[c].hits;
            if let Some(idx) = idx_opt {
                for r in 0..vis {
                    let pos = self.scroll + r;
                    if pos < 0 || pos as usize >= hits.len() {
                        break;
                    }
                    let y0 = rows_top + r * row_h;
                    let is_sel = c == self.sel_col && pos as usize == self.sel_row;
                    let is_hover = self.hover == Some((c, pos as usize));
                    if is_sel {
                        let old_pen = SelectObject(hdc, self.pen_null);
                        let old_br = SelectObject(hdc, self.br_ink);
                        RoundRect(
                            hdc,
                            x0,
                            y0 + self.sc(2),
                            x1,
                            y0 + row_h - self.sc(2),
                            self.sc(16),
                            self.sc(16),
                        );
                        SelectObject(hdc, old_pen);
                        SelectObject(hdc, old_br);
                    } else if is_hover {
                        self.fill(hdc, x0, y0 + self.sc(2), cw, row_h - self.sc(4), self.br_hover);
                    }

                    let path = idx.path_of(hits[pos as usize] as usize);
                    self.draw_row(hdc, &path, x0 + inset, y0, cw - 2 * inset, row_h, is_sel);
                }
            }
        }

        // ---------- 空状态 ----------
        self.draw_empty(hdc, rows_top, rows_bottom);

        // ---------- 底部状态栏 ----------
        let sy = h - self.footer_h();
        self.fill(hdc, 0, sy, w, 1, self.br_hair);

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
        let hint = "↑↓ 选择 · ←→ 换列 · Enter 打开 · Esc 清空 · F5 重建索引";

        SelectObject(hdc, self.fonts.hint);
        let hint_w = text_w(hdc, hint);
        let show_hint = w - 2 * pad - hint_w > self.sc(260);
        if show_hint {
            SetTextColor(hdc, C_FAINT);
            let mut rc_hint = RECT { left: w - pad - hint_w - self.sc(8), top: sy + 1, right: w - pad, bottom: h };
            draw_text(hdc, hint, &mut rc_hint, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        SelectObject(hdc, self.fonts.foot);
        SetTextColor(hdc, if self.indexing { C_MUTED } else { C_INK });
        let lr = if show_hint { w - pad - hint_w - self.sc(24) } else { w - pad };
        let mut rc_left = RECT { left: pad, top: sy + 1, right: lr, bottom: h };
        draw_text(hdc, &left, &mut rc_left, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    }

    /// 一行结果：所在目录用灰色小字，文件名用墨色加粗；选中时反白
    unsafe fn draw_row(&self, hdc: HDC, path: &str, left: i32, y0: i32, avail: i32, row_h: i32, is_sel: bool) {
        let (parent, name) = match path.rfind('\\') {
            Some(i) if i + 1 < path.len() => (&path[..=i], &path[i + 1..]),
            _ => ("", path),
        };
        // 文件名始终从列左边对齐起笔：先写加粗文件名，再在右侧跟一段灰色目录（放不下就省略或隐藏）
        let strong = if is_sel { C_PAPER } else { C_INK };
        let muted = if is_sel { C_ON_INK_MUTED } else { C_MUTED };
        let v_flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        let gap = self.sc(8);

        SelectObject(hdc, self.fonts.name);
        let name_w = text_w(hdc, name);

        // 文件名本身超宽：截断文件名，保住名字开头
        if name_w > avail {
            SetTextColor(hdc, strong);
            let mut rc = RECT { left, top: y0, right: left + avail + self.sc(4), bottom: y0 + row_h };
            draw_text(hdc, name, &mut rc, DT_LEFT | DT_END_ELLIPSIS | v_flags);
            return;
        }

        SetTextColor(hdc, strong);
        let mut rc_name = RECT { left, top: y0, right: left + name_w + self.sc(8), bottom: y0 + row_h };
        draw_text(hdc, name, &mut rc_name, DT_LEFT | v_flags);

        // 目录跟在文件名后面，用灰色正文；列头已经写了盘符，这里从盘符之后开始显示
        let room = avail - name_w - gap;
        if !parent.is_empty() && room > self.sc(36) {
            SelectObject(hdc, self.fonts.row);
            if let Some(p) = shorten_parent(hdc, parent, room) {
                SetTextColor(hdc, muted);
                let mut rc_p = RECT {
                    left: left + name_w + gap,
                    top: y0,
                    right: left + avail + self.sc(4),
                    bottom: y0 + row_h,
                };
                draw_text(hdc, &p, &mut rc_p, DT_LEFT | v_flags);
            }
        }
    }

    /// 空状态：一句大字 + 一句灰字说明，居中放在结果区
    unsafe fn draw_empty(&self, hdc: HDC, rows_top: i32, rows_bottom: i32) {
        let w = self.width;
        let pad = self.pad_x();
        let (title, sub): (&str, &str) = if !self.query_active {
            (
                "输入文件名，立即搜索",
                "支持 *.rs、ext:png is:dir、-ext:tmp；按 F5 重建索引",
            )
        } else if self.total == 0 {
            let any_ready = self.slots.iter().any(|s| *s == SlotState::Ready);
            if !any_ready || self.indexing {
                ("正在建立索引…", "已建缓存的盘会立即出现结果，其余盘就绪后自动刷新")
            } else {
                ("没有找到匹配项", "换个关键词试试，或按 F5 重建索引")
            }
        } else {
            return;
        };

        let area_h = rows_bottom - rows_top;
        let title_h = self.sc(36);
        let sub_h = self.sc(24);
        let gap = self.sc(10);
        let block = title_h + gap + sub_h;
        let y = rows_top + ((area_h - block) / 2).max(self.sc(24));

        SelectObject(hdc, self.fonts.title);
        SetTextColor(hdc, C_INK);
        let mut rc_t = RECT { left: pad, top: y, right: w - pad, bottom: y + title_h };
        draw_text(
            hdc,
            title,
            &mut rc_t,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );

        SelectObject(hdc, self.fonts.sub);
        SetTextColor(hdc, C_MUTED);
        let sy = y + title_h + gap;
        let mut rc_s = RECT { left: pad, top: sy, right: w - pad, bottom: sy + sub_h };
        draw_text(
            hdc,
            sub,
            &mut rc_s,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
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

/// 目录缩略：整个放得下就原样返回；否则缩成 `C:\…\最后几级\`，从尾部往前保留能放下的层级。
/// 调用前 HDC 里必须已选好测量用的正文字体。连根目录都放不下时返回 None。
unsafe fn shorten_parent(hdc: HDC, parent: &str, max_w: i32) -> Option<String> {
    // 列头已经写了盘符，这里省掉 "C:\"，把宽度留给真正有用的目录层级
    let rel = if parent.len() >= 3 && parent.as_bytes()[1] == b':' && parent.as_bytes()[2] == b'\\' {
        &parent[3..]
    } else {
        parent
    };
    if rel.is_empty() {
        return None;
    }
    if text_w(hdc, rel) <= max_w {
        return Some(rel.to_string());
    }
    let trimmed = rel.trim_end_matches('\\');
    let parts: Vec<&str> = trimmed.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    // 从尾部往前保留能放下的层级，前面用省略号顶替
    let mut kept: Vec<&str> = Vec::new();
    for seg in parts.iter().rev() {
        kept.insert(0, seg);
        let cand = format!("…\\{}\\", kept.join("\\"));
        if text_w(hdc, &cand) > max_w {
            kept.remove(0);
            break;
        }
    }
    if kept.is_empty() {
        None
    } else {
        Some(format!("…\\{}\\", kept.join("\\")))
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