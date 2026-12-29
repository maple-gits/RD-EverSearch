//! 磁盘索引缓存：%LOCALAPPDATA%\RD-EverSearch\<盘符>.idx
//! 让第二次启动无需重新扫盘即可进入搜索（非管理员模式下尤其重要）。
//!
//! 文件格式（全部小端）：
//!   magic  : 8 字节 "ERSIDX01"
//!   count  : u32
//!   saved  : u64  Unix 秒
//!   count 个变长记录： parent:u32 | flags:u8 | name_len:u16 | name(UTF-8)

use crate::index::{Index, Source};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 8] = b"ERSIDX02";

pub fn cache_dir() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA") {
        Some(v) if !v.is_empty() => PathBuf::from(v).join("RD-EverSearch"),
        _ => std::env::temp_dir().join("RD-EverSearch"),
    }
}

pub fn cache_path(drive: &str) -> PathBuf {
    cache_dir().join(format!("{}.idx", drive.trim_end_matches(':')))
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn save(idx: &Index) -> std::io::Result<()> {
    fs::create_dir_all(cache_dir())?;
    let tmp = cache_path(&idx.drive).with_extension("tmp");
    {
        let f = File::create(&tmp)?;
        let mut w = BufWriter::with_capacity(1 << 20, f);
        w.write_all(MAGIC)?;
        w.write_all(&(idx.len() as u32).to_le_bytes())?;
        w.write_all(&now_unix().to_le_bytes())?;
        for i in 0..idx.len() {
            let nb = idx.names[i].as_bytes();
            let len = nb.len().min(u16::MAX as usize);
            w.write_all(&idx.parents[i].to_le_bytes())?;
            w.write_all(&[idx.flags[i]])?;
            w.write_all(&(len as u16).to_le_bytes())?;
            w.write_all(&nb[..len])?;
        }
        w.flush()?;
    }
    fs::rename(&tmp, cache_path(&idx.drive))?;
    Ok(())
}

pub fn load(drive: &str) -> Option<Index> {
    let t0 = Instant::now();
    let data = fs::read(cache_path(drive)).ok()?;
    if data.len() < 20 || &data[0..8] != MAGIC {
        return None;
    }
    let count = u32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    let saved_at = u64::from_le_bytes(data[12..20].try_into().ok()?);

    let mut names: Vec<String> = Vec::with_capacity(count);
    let mut parents: Vec<u32> = Vec::with_capacity(count);
    let mut flags: Vec<u8> = Vec::with_capacity(count);

    let mut p = 20usize;
    for _ in 0..count {
        if p + 7 > data.len() {
            return None;
        }
        let parent = u32::from_le_bytes([data[p], data[p + 1], data[p + 2], data[p + 3]]);
        let flag = data[p + 4];
        let nlen = u16::from_le_bytes([data[p + 5], data[p + 6]]) as usize;
        p += 7;
        if p + nlen > data.len() {
            return None;
        }
        let name = String::from_utf8_lossy(&data[p..p + nlen]).into_owned();
        p += nlen;
        names.push(name);
        parents.push(parent);
        flags.push(flag);
    }

    Some(Index {
        drive: drive.to_string(),
        names,
        parents,
        flags,
        source: Source::Cache,
        build_ms: t0.elapsed().as_millis(),
        saved_at,
    })
}