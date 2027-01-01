//! 回退方案：当没有管理员权限、或分区不是 NTFS 时，遍历目录树。
//!
//! 两个提速点：
//! 1. `FindFirstFileExW(FindExInfoBasic, FIND_FIRST_EX_LARGE_FETCH)`：不返回 8.3 短文件名、
//!    一次取更大的目录缓冲，比标准库 `read_dir` 少很多系统调用；
//! 2. 把盘符根目录下的每个顶层目录丢进线程池并行遍历（NVMe/SSD 上能明显摊薄单目录延迟），
//!    各线程先写自己的局部片段，最后按序拼进全局索引，几乎无锁竞争。
//!
//! 另外，遍历索引和 MFT 索引都会统一调用 [`expand_reparse_dirs`]：
//! 对用户创建的目录符号链接 / junction（非隐藏、非系统兼容链接）额外展开一份子树，
//! 让链接路径和本地真实路径都能被检索到；同时做环检测，避免死循环或重复膨胀。
#![allow(non_snake_case)]

use crate::index::{Index, Source, ATTR_DIR, ATTR_REPARSE, ROOT};
use crate::sys::{HANDLE, INVALID_HANDLE_VALUE};
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::ffi::{c_void, OsString};
use std::mem::zeroed;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering as AtomicOrdering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
const FIND_EX_INFO_BASIC: i32 = 1;
const FIND_EX_SEARCH_NAME_MATCH: i32 = 0;
const FIND_FIRST_EX_LARGE_FETCH: u32 = 0x2;
const MAX_DEPTH: u32 = 48;
/// 单次建索引最多跟随的目录链接数，防止异常磁盘结构导致索引无限膨胀
const MAX_FOLLOW_LINKS: usize = 512;
/// 目录链接展开进索引的最大层数
const MAX_FOLLOW_DEPTH: u32 = 32;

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

fn child_path(parent: &[u16], name: &[u16]) -> Vec<u16> {
    let mut child: Vec<u16> = Vec::with_capacity(parent.len() + name.len() + 2);
    child.extend_from_slice(parent);
    if !child.ends_with(&[b'\\' as u16]) {
        child.push(b'\\' as u16);
    }
    child.extend_from_slice(name);
    child
}

fn os_path(wide: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(wide))
}

/// 把 `\\?\C:\...` / `\\?\UNC\...` 规范成普通路径并转小写，用于不区分大小写的比较
fn normalize_canonical(p: &Path) -> String {
    let s = p.to_string_lossy();
    let s = if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    };
    let trimmed = s.trim_end_matches('\\');
    if trimmed.is_empty() {
        s.to_lowercase()
    } else {
        trimmed.to_lowercase()
    }
}

/// `prefix` 是否等于 `full` 或是它的目录前缀（按 `\` 边界）
fn path_is_prefix(prefix: &str, full: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    if prefix == full {
        return true;
    }
    full.len() > prefix.len()
        && full.starts_with(prefix)
        && full.as_bytes()[prefix.len()] == b'\\'
}

/// 解析目录链接/junction 的目标真实目录；目标不存在（悬空链接）或不是目录时返回 None
fn resolve_dir_link(wide: &[u16]) -> Option<String> {
    let p = os_path(wide);
    let meta = std::fs::metadata(&p).ok()?;
    if !meta.is_dir() {
        return None;
    }
    let canon = std::fs::canonicalize(&p).ok()?;
    Some(normalize_canonical(&canon))
}

/// 把当前逻辑路径（小写）映射到真实路径：依次应用当前 DFS 链上的目录链接别名
fn map_canonical(logical_lower: &str, aliases: &[(String, String)]) -> String {
    let mut cur = logical_lower.to_string();
    for (logical, target) in aliases {
        if path_is_prefix(logical, &cur) {
            let suffix = &cur[logical.len()..];
            cur = format!("{}{}", target, suffix);
        }
    }
    cur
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
                let mut flag = 0u8;
                if is_dir {
                    flag |= ATTR_DIR;
                }
                if is_reparse {
                    flag |= ATTR_REPARSE;
                }
                frag.flags.push(flag);
                // 符号链接 / 目录联接（junction）这里先不递归；建完索引后由
                // expand_reparse_dirs 统一追加别名路径，避免遍历阶段死循环。
                if is_dir && !is_reparse && depth < MAX_DEPTH {
                    children.push((child_path(&dir_path, name), idx));
                }
            });
        }
        for (child, idx) in children.into_iter().rev() {
            stack.push((child, idx, depth + 1));
        }
    }
    frag
}

/// 把一个目录（通常是某个链接/junction 指向的真实目录，通过链接路径访问）的直接子项
/// 追加到已有索引数组里，并递归处理普通子目录以及其内部嵌套的目录链接。
fn walk_children_into(
    names: &mut Vec<String>,
    parents: &mut Vec<u32>,
    flags: &mut Vec<u8>,
    dir_path: &[u16],
    dir_idx: u32,
    depth: u32,
    aliases: &mut Vec<(String, String)>,
    followed: &mut usize,
) {
    let mut children: Vec<(Vec<u16>, u32, bool)> = Vec::new();
    unsafe {
        for_each_child(dir_path, |name, attrs| {
            let idx = names.len() as u32;
            names.push(String::from_utf16_lossy(name));
            parents.push(dir_idx);
            let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
            let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
            let mut flag = 0u8;
            if is_dir {
                flag |= ATTR_DIR;
            }
            if is_reparse {
                flag |= ATTR_REPARSE;
            }
            flags.push(flag);
            if is_dir && depth < MAX_FOLLOW_DEPTH {
                children.push((child_path(dir_path, name), idx, is_reparse));
            }
        });
    }

    for (child, child_idx, is_reparse) in children {
        if !is_reparse {
            walk_children_into(names, parents, flags, &child, child_idx, depth + 1, aliases, followed);
            continue;
        }
        if *followed >= MAX_FOLLOW_LINKS {
            continue;
        }
        // 隐藏/系统 junction 多为 Windows 兼容性链接，不跟随
        let pb = os_path(&child);
        if let Ok(meta) = std::fs::symlink_metadata(&pb) {
            if meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                continue;
            }
        } else {
            continue;
        }
        let Some(target) = resolve_dir_link(&child) else {
            continue; // 悬空链接
        };
        let logical = String::from_utf16_lossy(&child).to_lowercase();
        let mapped = map_canonical(&logical, aliases);
        if target == mapped || path_is_prefix(&target, &mapped) {
            continue; // 自指或指向当前路径的祖先，跟随会死循环
        }
        if aliases.iter().any(|(l, t)| l == &mapped || t == &target) {
            continue; // 这条 DFS 链上已经跟随过同一个链接/目标（互指环）
        }
        *followed += 1;
        aliases.push((mapped, target));
        walk_children_into(names, parents, flags, &child, child_idx, depth + 1, aliases, followed);
        aliases.pop();
    }
}

/// 对已有索引中的目录链接 / junction 追加一份「链接路径下的子树」。
///
/// 这样在 GUI 和 CLI 中搜索同一个文件名时，会同时出现：
/// - 本地真实路径（例如 `D:\Shared\Skills\ppt-master\SKILL.md`）
/// - 软链接/junction 路径（例如 `C:\...\.user_skills\ppt-master\SKILL.md`）
///
/// 只处理非隐藏、非系统的目录 reparse point；悬空链接跳过；环路会被截断。
pub fn expand_reparse_dirs(idx: &mut Index) {
    let links: Vec<(u32, String)> = (0..idx.len())
        .filter_map(|i| {
            let f = idx.flags[i];
            if f & (ATTR_REPARSE | ATTR_DIR) == (ATTR_REPARSE | ATTR_DIR) {
                Some((i as u32, idx.path_of(i)))
            } else {
                None
            }
        })
        .collect();

    let mut total_followed = 0usize;
    for (link_idx, path) in links {
        if total_followed >= MAX_FOLLOW_LINKS {
            break;
        }
        let wide: Vec<u16> = path.encode_utf16().collect();
        let pb = os_path(&wide);
        // 只跟随用户创建的链接；Windows 自带的兼容性 junction 一般带隐藏/系统属性
        let Ok(meta) = std::fs::symlink_metadata(&pb) else {
            continue;
        };
        if meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
            continue;
        }
        let Some(target) = resolve_dir_link(&wide) else {
            continue; // 悬空 junction / 非目录
        };
        let logical = path.to_lowercase();
        if target == logical || path_is_prefix(&target, &logical) {
            continue; // 自指、指向祖先目录（如盘符根）的链接不展开
        }

        let mut aliases = vec![(logical, target)];
        let mut followed = 1usize;
        walk_children_into(
            &mut idx.names,
            &mut idx.parents,
            &mut idx.flags,
            &wide,
            link_idx,
            0,
            &mut aliases,
            &mut followed,
        );
        total_followed += followed;
    }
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
                top_dirs.push((child_path(&root_path, name), nm));
            } else {
                names.push(nm);
                parents.push(0);
                let mut flag = 0u8;
                if is_dir {
                    flag |= ATTR_DIR;
                }
                if is_reparse {
                    flag |= ATTR_REPARSE;
                }
                flags.push(flag);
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

/// 启动增量刷新的一条新增记录（parent 为追加后的最终下标）。
pub struct DeltaEntry {
    pub parent: u32,
    pub name: String,
    pub flag: u8,
}

fn cmp_name_ci(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        let ia = a.bytes().map(|c| c.to_ascii_lowercase());
        let ib = b.bytes().map(|c| c.to_ascii_lowercase());
        return ia.cmp(ib);
    }
    // 非 ASCII 文件名比较不分配临时小写字符串；排序和二分查找会调用百万次。
    let mut ia = a.chars().flat_map(|c| c.to_lowercase());
    let mut ib = b.chars().flat_map(|c| c.to_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
            }
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

fn parent_range(idx: &Index, order: &[u32], parent: u32) -> Range<usize> {
    let lo = order.partition_point(|&i| idx.parents[i as usize] < parent);
    let hi = lo + order[lo..].partition_point(|&i| idx.parents[i as usize] <= parent);
    lo..hi
}

fn find_child_in(
    idx: &Index,
    order: &[u32],
    range: Range<usize>,
    name: &str,
) -> Option<u32> {
    let mut l = range.start;
    let mut r = range.end;
    while l < r {
        let m = (l + r) / 2;
        let i = order[m] as usize;
        match cmp_name_ci(&idx.names[i], name) {
            Ordering::Less => l = m + 1,
            Ordering::Greater => r = m,
            Ordering::Equal => return Some(i as u32),
        }
    }
    None
}

enum ScanJob {
    /// 已存在于旧索引中的目录：只枚举直接子项并查找新增项
    Existing {
        path: Vec<u16>,
        old_idx: u32,
        depth: u32,
    },
    /// 新发现目录的整棵子树：所有后代都是新增项，不再查旧索引
    NewDir {
        path: Vec<u16>,
        parent_global: u32,
        depth: u32,
    },
}

struct ScanQueue {
    jobs: Mutex<VecDeque<ScanJob>>,
    cv: Condvar,
    pending: AtomicUsize,
}

impl ScanQueue {
    fn new() -> Self {
        Self {
            jobs: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
            pending: AtomicUsize::new(0),
        }
    }

    fn push(&self, job: ScanJob) {
        let mut q = self.jobs.lock().unwrap();
        q.push_back(job);
        self.pending.fetch_add(1, AtomicOrdering::SeqCst);
        drop(q);
        self.cv.notify_one();
    }

    fn pop(&self) -> Option<ScanJob> {
        let mut q = self.jobs.lock().unwrap();
        loop {
            if let Some(job) = q.pop_front() {
                return Some(job);
            }
            if self.pending.load(AtomicOrdering::SeqCst) == 0 {
                return None;
            }
            q = self.cv.wait(q).unwrap();
        }
    }

    fn done_one(&self) {
        let _q = self.jobs.lock().unwrap();
        if self.pending.fetch_sub(1, AtomicOrdering::SeqCst) == 1 {
            self.cv.notify_all();
        }
    }
}

struct ScanWorker<'a> {
    idx: &'a Index,
    order: &'a [u32],
    queue: &'a ScanQueue,
    next_id: &'a AtomicU32,
    out: Vec<(u32, DeltaEntry)>,
}

impl<'a> ScanWorker<'a> {
    fn run_job(&mut self, job: ScanJob) {
        match job {
            ScanJob::Existing {
                path,
                old_idx,
                depth,
            } => self.scan_existing(path, old_idx, depth),
            ScanJob::NewDir {
                path,
                parent_global,
                depth,
            } => self.scan_new_dir(path, parent_global, depth),
        }
    }

    fn next_global_id(&self) -> u32 {
        self.next_id.fetch_add(1, AtomicOrdering::Relaxed)
    }

    fn flag_of(attrs: u32) -> (bool, bool, u8) {
        let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
        let mut flag = 0u8;
        if is_dir {
            flag |= ATTR_DIR;
        }
        if is_reparse {
            flag |= ATTR_REPARSE;
        }
        (is_dir, is_reparse, flag)
    }

    fn scan_existing(&mut self, dir_path: Vec<u16>, old_parent: u32, depth: u32) {
        let range = parent_range(self.idx, self.order, old_parent);
        unsafe {
            for_each_child(&dir_path, |name, attrs| {
                let nm = String::from_utf16_lossy(name);
                let (is_dir, is_reparse, flag) = Self::flag_of(attrs);
                let existing = find_child_in(self.idx, self.order, range.clone(), &nm);
                match existing {
                    Some(i) => {
                        if is_dir && !is_reparse && depth < MAX_DEPTH {
                            self.queue.push(ScanJob::Existing {
                                path: child_path(&dir_path, name),
                                old_idx: i,
                                depth: depth + 1,
                            });
                        }
                    }
                    None => {
                        let id = self.next_global_id();
                        self.out.push((
                            id,
                            DeltaEntry {
                                parent: old_parent,
                                name: nm,
                                flag,
                            },
                        ));
                        if is_dir && !is_reparse && depth < MAX_DEPTH {
                            self.queue.push(ScanJob::NewDir {
                                path: child_path(&dir_path, name),
                                parent_global: id,
                                depth: depth + 1,
                            });
                        }
                    }
                }
            });
        }
    }

    fn scan_new_dir(&mut self, dir_path: Vec<u16>, parent_global: u32, depth: u32) {
        unsafe {
            for_each_child(&dir_path, |name, attrs| {
                let (is_dir, is_reparse, flag) = Self::flag_of(attrs);
                let id = self.next_global_id();
                self.out.push((
                    id,
                    DeltaEntry {
                        parent: parent_global,
                        name: String::from_utf16_lossy(name),
                        flag,
                    },
                ));
                if is_dir && !is_reparse && depth < MAX_DEPTH {
                    self.queue.push(ScanJob::NewDir {
                        path: child_path(&dir_path, name),
                        parent_global: id,
                        depth: depth + 1,
                    });
                }
            });
        }
    }
}

/// 扫描当前索引中尚不存在的「新增文件 / 新增目录」。
///
/// 只建一个 4 字节/条的排序下标数组（约 2 MB/50 万条）用于按父目录 + 文件名查找，
/// 不复制旧索引，也不保存 FRN / USN 等额外字段；新条目在 `apply_delta` 中原地追加。
/// 目录任务以单个目录为粒度交给线程池动态领取，避免某个顶层大目录（例如文档目录）
/// 把耗时压在一条线程上；新条目分配全局下标后按分配顺序返回，保证父指针总是指向更早节点。
/// 仅做增量补齐：已删除文件、改名和新的目录链接别名不在这里处理，按 F5 全量重建。
pub fn scan_new_entries(idx: &Index) -> Vec<DeltaEntry> {
    let base = idx.len() as u32;
    if base == 0 {
        return Vec::new();
    }
    let mut order: Vec<u32> = (0..base).collect();
    order.sort_unstable_by(|&a, &b| {
        let pa = idx.parents[a as usize];
        let pb = idx.parents[b as usize];
        pa.cmp(&pb).then_with(|| {
            cmp_name_ci(&idx.names[a as usize], &idx.names[b as usize])
        })
    });

    let root_path: Vec<u16> = format!("{}\\", idx.drive).encode_utf16().collect();
    let queue = ScanQueue::new();
    queue.push(ScanJob::Existing {
        path: root_path,
        old_idx: 0,
        depth: 0,
    });
    let next_id = AtomicU32::new(base);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);

    let parts: Vec<Vec<(u32, DeltaEntry)>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(threads);
        for _ in 0..threads {
            let queue = &queue;
            let order = &order;
            let next_id = &next_id;
            handles.push(scope.spawn(move || {
                let mut worker = ScanWorker {
                    idx,
                    order,
                    queue,
                    next_id,
                    out: Vec::new(),
                };
                while let Some(job) = queue.pop() {
                    worker.run_job(job);
                    queue.done_one();
                }
                worker.out
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("scan worker panicked"))
            .collect()
    });

    let mut all: Vec<(u32, DeltaEntry)> = parts.into_iter().flatten().collect();
    all.sort_unstable_by_key(|(id, _)| *id);
    all.into_iter().map(|(_, e)| e).collect()
}

/// 把启动增量扫描的结果原地追加到既有索引，返回新增条目数。
pub fn apply_delta(idx: &mut Index, delta: Vec<DeltaEntry>) -> usize {
    let added = delta.len();
    for e in delta {
        let parent = if e.parent == ROOT || (e.parent as usize) < idx.len() {
            e.parent
        } else {
            0
        };
        idx.names.push(e.name);
        idx.parents.push(parent);
        idx.flags.push(e.flag);
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn path_prefix_and_canonical_helpers() {
        assert!(path_is_prefix(r"c:", r"c:\link"));
        assert!(path_is_prefix(r"c:\a", r"c:\a\b"));
        assert!(!path_is_prefix(r"c:\a", r"c:\ab"));
        assert!(path_is_prefix(r"c:\a", r"c:\a"));

        let aliases = vec![
            (r"c:\alias".to_string(), r"e:\real".to_string()),
            (r"e:\real\sub\link2".to_string(), r"d:\other".to_string()),
        ];
        assert_eq!(
            map_canonical(r"c:\alias\sub\link2\x.txt", &aliases),
            r"d:\other\x.txt"
        );
    }

    #[cfg(windows)]
    #[test]
    fn scan_new_entries_adds_only_new_files() {
        let base = std::env::temp_dir().join(format!("rd-es-delta-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sub")).unwrap();
        std::fs::write(base.join("old.txt"), b"x").unwrap();

        let mut idx = Index {
            drive: base.to_string_lossy().into_owned(),
            names: vec![String::new()],
            parents: vec![ROOT],
            flags: vec![ATTR_DIR],
            source: Source::Walk,
            build_ms: 0,
            saved_at: 0,
        };
        let first = scan_new_entries(&idx);
        assert!(first.iter().any(|e| e.name == "old.txt"));
        assert!(first.iter().any(|e| e.name == "sub"));
        apply_delta(&mut idx, first);

        // 再扫一次不应重复追加已有文件
        let again = scan_new_entries(&idx);
        assert!(again.is_empty(), "已有条目被重复扫描: {}", again.len());

        // 新增嵌套目录与文件，只应返回新增部分
        std::fs::create_dir_all(base.join("sub/deep")).unwrap();
        std::fs::write(base.join("sub/new.txt"), b"x").unwrap();
        std::fs::write(base.join("sub/deep/deeper.txt"), b"x").unwrap();
        let fresh = scan_new_entries(&idx);
        let names: Vec<&str> = fresh.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"new.txt"));
        assert!(names.contains(&"deep"));
        assert!(names.contains(&"deeper.txt"));
        assert!(!names.contains(&"old.txt"));
        apply_delta(&mut idx, fresh);

        let all: Vec<&str> = idx.names.iter().map(|s| s.as_str()).collect();
        assert!(all.contains(&"old.txt"));
        assert!(all.contains(&"new.txt"));
        assert!(all.contains(&"deeper.txt"));
        for i in 0..idx.len() {
            let p = idx.parents[i];
            assert!(p == ROOT || (p as usize) < i, "父指针必须指向更早节点");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn expands_junction_and_avoids_cycle() {
        let base = std::env::temp_dir().join(format!("rd-es-link-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let real = base.join("real");
        let nested = real.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(real.join("TargetFile.txt"), b"x").unwrap();
        std::fs::write(nested.join("Nested.txt"), b"x").unwrap();

        let link = base.join("link");
        let status = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                link.to_str().unwrap(),
                real.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "创建 junction 失败");

        // 在真实目录内再放一个指回真实目录的 junction，验证不会死循环
        let cycle = real.join("loop");
        let _ = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                cycle.to_str().unwrap(),
                real.to_str().unwrap(),
            ])
            .status();

        // 直接验证链接路径下能展开出文件与嵌套目录，并且环检测生效
        let mut names = vec![String::new(), "link".to_string(), "real".to_string()];
        let mut parents = vec![ROOT, 0, 0];
        let mut flags = vec![ATTR_DIR, ATTR_DIR | ATTR_REPARSE, ATTR_DIR];
        let wide: Vec<u16> = link.to_string_lossy().encode_utf16().collect();
        let mut aliases = vec![(
            link.to_string_lossy().to_lowercase(),
            real.to_string_lossy().to_lowercase(),
        )];
        let mut followed = 1usize;
        walk_children_into(
            &mut names,
            &mut parents,
            &mut flags,
            &wide,
            1,
            0,
            &mut aliases,
            &mut followed,
        );
        assert!(names.iter().any(|n| n == "TargetFile.txt"));
        assert!(names.iter().any(|n| n == "Nested.txt"));
        assert!(names.len() < 50, "环检测失效，索引异常膨胀");

        let _ = std::fs::remove_dir_all(&base);
    }
}