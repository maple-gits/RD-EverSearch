//! 内存索引结构：所有条目按「名字 + 父节点下标 + 标志位」扁平存储，
//! 不预先拼完整路径，避免每个条目都存一份长路径造成的内存膨胀。

use std::collections::HashMap;
use std::time::Instant;

/// 根目录的父节点哨兵值
pub const ROOT: u32 = u32::MAX;
pub const ATTR_DIR: u8 = 1;
pub const ATTR_REPARSE: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// 直接枚举 NTFS MFT（需要管理员权限）
    Mft,
    /// 目录遍历回退（非管理员 / 非 NTFS 分区 / exFAT 等）
    Walk,
    /// 磁盘缓存加载
    Cache,
}

impl Source {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Source::Mft => "MFT",
            Source::Walk => "遍历",
            Source::Cache => "缓存",
        }
    }
}

/// 从 MFT / USN 记录解析出来的原始条目
pub struct Record {
    pub frn: u64,
    pub parent_frn: u64,
    pub name: String,
    pub attrs: u32,
}

pub struct Index {
    pub drive: String,
    pub names: Vec<String>,
    pub parents: Vec<u32>,
    pub flags: Vec<u8>,
    pub source: Source,
    pub build_ms: u128,
    /// 缓存写入时的 Unix 时间戳（秒）；实时构建的索引为 0
    pub saved_at: u64,
}

impl Index {
    #[inline]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    #[inline]
    pub fn is_dir(&self, i: usize) -> bool {
        self.flags[i] & ATTR_DIR != 0
    }

    #[allow(dead_code)]
    #[inline]
    pub fn is_reparse(&self, i: usize) -> bool {
        self.flags[i] & ATTR_REPARSE != 0
    }

    /// 沿父指针回溯拼出完整路径，如 `C:\Windows\System32\cmd.exe`
    pub fn path_of(&self, i: usize) -> String {
        let mut parts: Vec<&str> = Vec::with_capacity(16);
        let mut cur = i as u32;
        let mut guard = 0usize;
        while cur != ROOT && (cur as usize) < self.names.len() && guard < 512 {
            let n = &self.names[cur as usize];
            if !n.is_empty() {
                parts.push(n.as_str());
            }
            cur = self.parents[cur as usize];
            guard += 1;
        }
        let mut s = String::with_capacity(64);
        s.push_str(&self.drive);
        s.push('\\');
        for (k, p) in parts.iter().rev().enumerate() {
            if k > 0 {
                s.push('\\');
            }
            s.push_str(p);
        }
        if s.len() == 3 && self.is_dir(i) {
            // "C:\" 本身
            return s;
        }
        s
    }

    /// 从 MFT 记录构建索引（两遍：先建 FRN → 下标映射，再回填父下标）
    pub fn from_records(drive: &str, recs: Vec<Record>) -> Index {
        let t0 = Instant::now();
        let n = recs.len();
        let mut map: HashMap<u64, u32> = HashMap::with_capacity(n + 16);
        let mut root_idx: Option<u32> = None;

        // 1) 找到真正的根目录（MFT 记录 5），并建立 FRN → 下标映射（同名硬链接保留首个）
        let mut root_name_idx = usize::MAX;
        for (i, r) in recs.iter().enumerate() {
            if r.frn == crate::sys::ROOT_FILE_REFERENCE && root_idx.is_none() {
                root_idx = Some(i as u32);
                root_name_idx = i;
            }
            map.entry(r.frn).or_insert(i as u32);
        }

        let r_idx = root_idx.unwrap_or_else(|| recs.len() as u32);

        let mut names: Vec<String> = Vec::with_capacity(n + 1);
        let mut parents: Vec<u32> = Vec::with_capacity(n + 1);
        let mut flags: Vec<u8> = Vec::with_capacity(n + 1);

        for (i, mut r) in recs.into_iter().enumerate() {
            let is_root = Some(i as u32) == root_idx;
            let mut name = std::mem::take(&mut r.name);
            if is_root || name == "." {
                // 根目录条目统一用空串表示
                if is_root {
                    name.clear();
                }
            }
            let mut flag = 0u8;
            if r.attrs & 0x10 != 0 || is_root {
                flag |= ATTR_DIR;
            }
            if r.attrs & 0x400 != 0 {
                flag |= ATTR_REPARSE;
            }
            let parent = if is_root {
                ROOT
            } else {
                // 找不到父目录时挂到根下，保证路径能拼出来
                *map.get(&r.parent_frn).unwrap_or(&r_idx)
            };
            names.push(name);
            parents.push(parent);
            flags.push(flag);
        }

        // 根目录条目缺失时补一个
        if root_idx.is_none() {
            names.push(String::new());
            parents.push(ROOT);
            flags.push(ATTR_DIR);
        }
        let _ = root_name_idx;

        Index {
            drive: drive.to_string(),
            names,
            parents,
            flags,
            source: Source::Mft,
            build_ms: t0.elapsed().as_millis(),
            saved_at: 0,
        }
    }

    /// 索引自身占用的近似字节数（名字堆 + 三个数组的容量）
    pub fn approx_bytes(&self) -> usize {
        let mut total = 0usize;
        for n in &self.names {
            total += n.len() + 24; // String 头
        }
        total += self.parents.capacity() * 4 + self.flags.capacity();
        total
    }
}