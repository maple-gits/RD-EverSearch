//! 回退方案：当没有管理员权限、或分区不是 NTFS 时，遍历目录树。
//!
//! 两个提速点：
//! 1. `FindFirstFileExW(FindExInfoBasic, FIND_FIRST_EX_LARGE_FETCH)`：不返回 8.3 短文件名、
//!    一次取更大的目录缓冲，比标准库 `read_dir` 少很多系统调用；
//! 2. 把盘符根目录下的每个顶层目录丢进线程池并行遍历（NVMe/SSD 上能明显摊薄单目录延迟），
//!    各线程先写自己的局部片段，最后按序拼进全局索引，几乎无锁竞争。
#![allow(non_snake_case)]

use crate::index::{Index, Source, ATTR_DIR, ATTR_REPARSE, ROOT};
use crate::sys::{HANDLE, INVALID_HANDLE_VALUE};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::zeroed;
use std::sync::Mutex;
use std::time::Instant;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FIND_EX_INFO_BASIC: i32 = 1;
const FIND_EX_SEARCH_NAME_MATCH: i32 = 0;
const FIND_FIRST_EX_LARGE_FETCH: u32 = 0x2;
const MAX_DEPTH: u32 = 48;

#[repr(C)]
struct FILETIME {
    dwLowDateTime: u32,
    dwHighDateTime: u32,
}

#[repr(C)]
struct WIN32_FIND_DATAW {
    dwFileAttributes: u32,
    ftCreationTime: FILETIME,
    ftLastAccessTime: FILETIME,
    ftLastWriteTime: FILETIME,
    nFileSizeHigh: u32,
    nFileSizeLow: u32,
    dwReserved0: u32,
    dwReserved1: u32,
    cFileName: [u16; 260],
    cAlternateFileName: [u16; 14],
}

#[link(name = "kernel32")]
extern "system" {
    fn FindFirstFileExW(
        lpFileName: *const u16,
        fInfoLevelId: i32,
        lpFindFileData: *mut WIN32_FIND_DATAW,
        fSearchOp: i32,
        lpSearchFilter: *mut c_void,
        dwAdditionalFlags: u32,
    ) -> HANDLE;
    fn FindNextFileW(hFindFile: HANDLE, lpFindFileData: *mut WIN32_FIND_DATAW) -> i32;
    fn FindClose(hFindFile: HANDLE) -> i32;
}

/// 一个子树的局部索引片段；parents 为 u32::MAX 表示挂到全局根目录
struct Frag {
    names: Vec<String>,
    parents: Vec<u32>,
    flags: Vec<u8>,
}

/// 遍历 `dir_path` 的所有直接子项，回调 (文件名 UTF-16 切片, 文件属性)
unsafe fn for_each_child(dir_path: &[u16], mut f: impl FnMut(&[u16], u32)) {
    let mut pat: Vec<u16> = Vec::with_capacity(dir_path.len() + 3);
    pat.extend_from_slice(dir_path);
    if !pat.ends_with(&[b'\\' as u16]) {
        pat.push(b'\\' as u16);
    }
    pat.push(b'*' as u16);
    pat.push(0);

    let mut fd: WIN32_FIND_DATAW = zeroed();
    let h = FindFirstFileExW(
        pat.as_ptr(),
        FIND_EX_INFO_BASIC,
        &mut fd,
        FIND_EX_SEARCH_NAME_MATCH,
        std::ptr::null_mut(),
        FIND_FIRST_EX_LARGE_FETCH,
    );
    if h == INVALID_HANDLE_VALUE {
        return;
    }
    loop {
        let name_len = fd.cFileName.iter().position(|&c| c == 0).unwrap_or(260);
        let is_dot = (name_len == 1 && fd.cFileName[0] == 0x2E)
            || (name_len == 2 && fd.cFileName[0] == 0x2E && fd.cFileName[1] == 0x2E);
        if name_len > 0 && !is_dot {
            f(&fd.cFileName[..name_len], fd.dwFileAttributes);
        }
        if FindNextFileW(h, &mut fd) == 0 {
            break;
        }
    }
    FindClose(h);
}

/// 深度优先遍历一个子树（串行，供线程池里的每个任务调用）
fn walk_subtree(start_path: Vec<u16>, root_name: String) -> Frag {
    let mut frag = Frag {
        names: vec![root_name],
        parents: vec![u32::MAX],
        flags: vec![ATTR_DIR],
    };
    let mut stack: Vec<(Vec<u16>, u32, u32)> = vec![(start_path, 0, 0)];

    while let Some((dir_path, dir_idx, depth)) = stack.pop() {
        let mut children: Vec<(Vec<u16>, u32)> = Vec::new();
        unsafe {
            for_each_child(&dir_path, |name, attrs| {
                let idx = frag.names.len() as u32;
                frag.names.push(String::from_utf16_lossy(name));
                frag.parents.push(dir_idx);
                let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
                let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
                if is_reparse {
                    // 符号链接 / 目录联接（junction）不跟随，避免死循环
                    frag.flags.push(ATTR_REPARSE);
                } else if is_dir {
                    frag.flags.push(ATTR_DIR);
                    if depth < MAX_DEPTH {
                        let mut child: Vec<u16> = Vec::with_capacity(dir_path.len() + name.len() + 2);
                        child.extend_from_slice(&dir_path);
                        if !child.ends_with(&[b'\\' as u16]) {
                            child.push(b'\\' as u16);
                        }
                        child.extend_from_slice(name);
                        children.push((child, idx));
                    }
                } else {
                    frag.flags.push(0);
                }
            });
        }
        for (child, idx) in children.into_iter().rev() {
            stack.push((child, idx, depth + 1));
        }
    }
    frag
}

pub fn walk_drive(drive: &str) -> Index {
    let t0 = Instant::now();

    // 全局索引：下标 0 为卷根目录
    let mut names: Vec<String> = Vec::with_capacity(1 << 16);
    let mut parents: Vec<u32> = Vec::with_capacity(1 << 16);
    let mut flags: Vec<u8> = Vec::with_capacity(1 << 16);
    names.push(String::new());
    parents.push(ROOT);
    flags.push(ATTR_DIR);

    let root_path: Vec<u16> = format!("{}\\", drive).encode_utf16().collect();
    // 顶层待并行遍历的目录：(完整路径, 目录名)
    let mut top_dirs: Vec<(Vec<u16>, String)> = Vec::new();

    unsafe {
        for_each_child(&root_path, |name, attrs| {
            let nm = String::from_utf16_lossy(name);
            let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
            let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
            if is_dir && !is_reparse {
                let mut child: Vec<u16> = Vec::with_capacity(root_path.len() + name.len() + 1);
                child.extend_from_slice(&root_path);
                child.extend_from_slice(name);
                top_dirs.push((child, nm));
            } else {
                names.push(nm);
                parents.push(0);
                flags.push(if is_reparse {
                    ATTR_REPARSE
                } else if is_dir {
                    ATTR_DIR
                } else {
                    0
                });
            }
        });
    }

    // 并行遍历各顶层子树；每个任务结果写到自己的槽位，最后按任务顺序合并
    let ntasks = top_dirs.len();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
        .min(ntasks.max(1));

    let mut frags: Vec<Option<Frag>> = (0..ntasks).map(|_| None).collect();
    if ntasks > 0 {
        if threads <= 1 || ntasks == 1 {
            for (k, (path, name)) in top_dirs.into_iter().enumerate() {
                frags[k] = Some(walk_subtree(path, name));
            }
        } else {
            let queue: Mutex<VecDeque<(usize, Vec<u16>, String)>> = Mutex::new(
                top_dirs
                    .into_iter()
                    .enumerate()
                    .map(|(k, (p, n))| (k, p, n))
                    .collect(),
            );
            let slots: Vec<Mutex<Option<Frag>>> = (0..ntasks).map(|_| Mutex::new(None)).collect();
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| loop {
                        let task = queue.lock().unwrap().pop_front();
                        match task {
                            Some((k, path, name)) => {
                                let frag = walk_subtree(path, name);
                                *slots[k].lock().unwrap() = Some(frag);
                            }
                            None => break,
                        }
                    });
                }
            });
            frags = slots.into_iter().map(|m| m.into_inner().unwrap()).collect();
        }
    }

    // 合并：局部下标整体平移到全局下标
    for frag in frags.into_iter().flatten() {
        let base = names.len() as u32;
        for i in 0..frag.names.len() {
            names.push(frag.names[i].clone());
            let p = frag.parents[i];
            parents.push(if p == u32::MAX { 0 } else { base + p });
            flags.push(frag.flags[i]);
        }
    }

    Index {
        drive: drive.to_string(),
        names,
        parents,
        flags,
        source: Source::Walk,
        build_ms: t0.elapsed().as_millis(),
        saved_at: 0,
    }
}