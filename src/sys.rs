//! Windows API 的最小 FFI 绑定（不引入任何第三方 crate）
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;

pub type HANDLE = isize;
pub type BOOL = i32;

pub const INVALID_HANDLE_VALUE: HANDLE = -1isize;
pub const GENERIC_READ: u32 = 0x8000_0000;
pub const FILE_SHARE_READ: u32 = 0x0000_0001;
pub const FILE_SHARE_WRITE: u32 = 0x0000_0002;
pub const FILE_SHARE_DELETE: u32 = 0x0000_0004;
pub const OPEN_EXISTING: u32 = 3;

/// CTL_CODE(FILE_DEVICE_FILE_SYSTEM=9, 44, METHOD_NEITHER=3, FILE_ANY_ACCESS=0)
pub const FSCTL_ENUM_USN_DATA: u32 = 0x0009_00B3;
pub const ERROR_HANDLE_EOF: u32 = 38;
pub const ERROR_ACCESS_DENIED: u32 = 5;

pub const DRIVE_REMOVABLE: u32 = 2;
pub const DRIVE_FIXED: u32 = 3;

/// 伪造的根目录文件引用号：NTFS 根目录固定为 MFT 记录 5
pub const ROOT_FILE_REFERENCE: u64 = 5;

#[repr(C)]
pub struct MFT_ENUM_DATA_V0 {
    pub StartFileReferenceNumber: u64,
    pub LowUsn: i64,
    pub HighUsn: i64,
}

#[repr(C)]
#[derive(Default)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: u32,
    pub PageFaultCount: u32,
    pub PeakWorkingSetSize: usize,
    pub WorkingSetSize: usize,
    pub QuotaPeakPagedPoolUsage: usize,
    pub QuotaPagedPoolUsage: usize,
    pub QuotaPeakNonPagedPoolUsage: usize,
    pub QuotaNonPagedPoolUsage: usize,
    pub PagefileUsage: usize,
    pub PeakPagefileUsage: usize,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *mut c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
    pub fn DeviceIoControl(
        hDevice: HANDLE,
        dwIoControlCode: u32,
        lpInBuffer: *const c_void,
        nInBufferSize: u32,
        lpOutBuffer: *mut c_void,
        nOutBufferSize: u32,
        lpBytesReturned: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> BOOL;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn GetLastError() -> u32;
    pub fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
    pub fn GetLogicalDriveStringsW(nBufferLength: u32, lpBuffer: *mut u16) -> u32;
    pub fn GetVolumeInformationW(
        lpRootPathName: *const u16,
        lpVolumeNameBuffer: *mut u16,
        nVolumeNameSize: u32,
        lpVolumeSerialNumber: *mut u32,
        lpMaximumComponentLength: *mut u32,
        lpFileSystemFlags: *mut u32,
        lpFileSystemNameBuffer: *mut u16,
        nFileSystemNameSize: u32,
    ) -> BOOL;
    pub fn SetConsoleOutputCP(wCodePageID: u32) -> BOOL;
    pub fn GetConsoleMode(hConsoleHandle: HANDLE, lpMode: *mut u32) -> BOOL;
    pub fn SetConsoleMode(hConsoleHandle: HANDLE, dwMode: u32) -> BOOL;
    pub fn GetStdHandle(nStdHandle: u32) -> HANDLE;
    pub fn AttachConsole(dwProcessId: u32) -> BOOL;
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HANDLE;
}

#[link(name = "psapi")]
extern "system" {
    pub fn GetProcessMemoryInfo(
        hProcess: HANDLE,
        ppsmemCounters: *mut PROCESS_MEMORY_COUNTERS,
        cb: u32,
    ) -> BOOL;
}

/// 转成以 NUL 结尾的 UTF-16 宽字符串
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 枚举所有本地磁盘（固定盘 + U 盘/移动盘），返回形如 `C:` 的盘符
pub fn fixed_drives() -> Vec<String> {
    let mut buf = [0u16; 512];
    let mut out = Vec::new();
    let n = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    if n == 0 || n >= buf.len() {
        return out;
    }
    let mut i = 0usize;
    while i < n {
        let start = i;
        while i < n && buf[i] != 0 {
            i += 1;
        }
        let s = String::from_utf16_lossy(&buf[start..i]); // 形如 "C:\"
        i += 1;
        if s.len() >= 2 {
            let root = wide(&s);
            let dt = unsafe { GetDriveTypeW(root.as_ptr()) };
            if dt == DRIVE_FIXED || dt == DRIVE_REMOVABLE {
                out.push(s[..2].to_string());
            }
        }
    }
    out.sort();
    out
}

/// 返回 (文件系统名, 卷序列号)，如 ("NTFS", 0x1234ABCD)
pub fn volume_info(drive: &str) -> Option<(String, u32)> {
    let root = wide(&format!("{}\\", drive));
    let mut fsbuf = [0u16; 32];
    let mut serial: u32 = 0;
    let mut max_comp: u32 = 0;
    let mut flags: u32 = 0;
    let ok = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            &mut max_comp,
            &mut flags,
            fsbuf.as_mut_ptr(),
            fsbuf.len() as u32,
        )
    };
    if ok == 0 {
        return None;
    }
    let end = fsbuf.iter().position(|&c| c == 0).unwrap_or(fsbuf.len());
    Some((String::from_utf16_lossy(&fsbuf[..end]), serial))
}

/// 返回卷标（可能为空字符串）；读不到时返回 None
pub fn volume_label(drive: &str) -> Option<String> {
    let root = wide(&format!("{}\\", drive));
    let mut buf = [0u16; 128];
    let ok = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if ok == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// 当前进程工作集（RSS），单位 MB（仅命令行版用于统计输出）
#[cfg(feature = "cli")]
pub fn working_set_mb() -> f64 {
    let mut pmc = PROCESS_MEMORY_COUNTERS::default();
    pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = unsafe { GetProcessMemoryInfo(-1isize, &mut pmc, pmc.cb) };
    if ok == 0 {
        0.0
    } else {
        pmc.WorkingSetSize as f64 / (1024.0 * 1024.0)
    }
}

/// 把控制台代码页切到 UTF-8，并尝试开启 ANSI 转义（Win10+ 控制台默认支持）
#[cfg(feature = "cli")]
pub fn init_console() -> bool {
    unsafe {
        SetConsoleOutputCP(65001);
        let h_out = GetStdHandle((-11i32) as u32); // STD_OUTPUT_HANDLE
        let mut mode: u32 = 0;
        if GetConsoleMode(h_out, &mut mode) != 0 {
            let enable_vt = 0x0004u32;
            if SetConsoleMode(h_out, mode | enable_vt) != 0 {
                return true;
            }
        }
        false
    }
}

/// GUI 子系统的 exe 从终端启动并带命令行参数时，附加到父进程的控制台以便打印输出
#[cfg(feature = "cli")]
pub fn attach_parent_console() {
    unsafe {
        AttachConsole((-1i32) as u32);
    }
}