//! 通过 FSCTL_ENUM_USN_DATA 直接枚举 NTFS 的 MFT 记录。
//! 这是 Everything 之所以「快」的根源：不遍历目录树，而是线性读取全盘目录项表。

use crate::index::Record;
use crate::sys::*;
use std::ffi::c_void;
use std::mem::size_of;

/// USN_RECORD 中文件引用号的有效位：低 48 位是 MFT 记录号，高 16 位是序列号
const MASK48: u64 = 0x0000_FFFF_FFFF_FFFF;
/// USN_RECORD_V2 的固定头长度
const USN_RECORD_HEADER: usize = 60;

pub fn is_ntfs(drive: &str) -> bool {
    matches!(volume_info(drive), Some((fs, _)) if fs.eq_ignore_ascii_case("NTFS"))
}

/// 读取指定 NTFS 卷的全部 MFT 记录。
/// 成功返回记录列表；失败返回 Win32 错误码（如 5 = 拒绝访问，说明没用管理员权限运行）。
pub fn read_mft(drive: &str) -> Result<Vec<Record>, u32> {
    let path = wide(&format!("\\\\.\\{}", drive)); // \\.\C:
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(unsafe { GetLastError() });
    }

    let mut med = MFT_ENUM_DATA_V0 {
        StartFileReferenceNumber: 0,
        LowUsn: 0,
        HighUsn: i64::MAX,
    };
    let buf_len: usize = 1 << 20; // 1 MiB 输出缓冲区
    let mut buf: Vec<u8> = vec![0u8; buf_len];
    let mut recs: Vec<Record> = Vec::with_capacity(1 << 16);

    let result = loop {
        let mut bytes: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_ENUM_USN_DATA,
                &med as *const MFT_ENUM_DATA_V0 as *const c_void,
                size_of::<MFT_ENUM_DATA_V0>() as u32,
                buf.as_mut_ptr() as *mut c_void,
                buf_len as u32,
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_HANDLE_EOF {
                break Ok(());
            }
            break Err(err);
        }
        let bytes = bytes as usize;
        if bytes <= 8 {
            break Ok(());
        }

        // 输出缓冲区前 8 字节是下一次调用的起始 FRN
        let next_frn = u64::from_le_bytes(buf[0..8].try_into().unwrap());

        parse_usn_buffer(&buf, bytes, &mut recs);

        med.StartFileReferenceNumber = next_frn;
        if next_frn == 0 {
            break Ok(());
        }
    };

    unsafe {
        CloseHandle(handle);
    }
    result.map(|_| recs)
}

/// 解析一段 FSCTL_ENUM_USN_DATA 输出缓冲区（前 8 字节为下一 FRN，其后是若干 USN_RECORD）
fn parse_usn_buffer(buf: &[u8], bytes: usize, recs: &mut Vec<Record>) {
    let mut off = 8usize;
    while off + USN_RECORD_HEADER <= bytes && off + USN_RECORD_HEADER <= buf.len() {
        let rec_len = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap()) as usize;
        if rec_len < USN_RECORD_HEADER || off + rec_len > bytes || off + rec_len > buf.len() {
            break; // 记录截断（理论不会发生），忽略尾部
        }
        let frn = u64::from_le_bytes(buf[off + 8..off + 16].try_into().unwrap()) & MASK48;
        let parent_frn = u64::from_le_bytes(buf[off + 16..off + 24].try_into().unwrap()) & MASK48;
        let attrs = u32::from_le_bytes(buf[off + 52..off + 56].try_into().unwrap());
        let name_len = u16::from_le_bytes(buf[off + 56..off + 58].try_into().unwrap()) as usize;
        let name_off = u16::from_le_bytes(buf[off + 58..off + 60].try_into().unwrap()) as usize;

        if name_len >= 2
            && name_off >= USN_RECORD_HEADER
            && off + name_off + name_len <= bytes
            && off + name_off + name_len <= buf.len()
            && name_len % 2 == 0
        {
            let raw = &buf[off + name_off..off + name_off + name_len];
            let units: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let name = String::from_utf16_lossy(&units);
            // 隐藏根目录下的 NTFS 元文件（$MFT、$Bitmap 等）
            let hidden_meta = parent_frn == ROOT_FILE_REFERENCE && name.starts_with('$');
            if !hidden_meta {
                recs.push(Record {
                    frn,
                    parent_frn,
                    name,
                    attrs,
                });
            }
        }
        off += rec_len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Index;

    /// 按 USN_RECORD_V2 的二进制布局拼一条记录
    fn push_rec(buf: &mut Vec<u8>, frn: u64, parent: u64, attrs: u32, name: &str) {
        let units: Vec<u16> = name.encode_utf16().collect();
        let name_bytes = units.len() * 2;
        let rec_len = (USN_RECORD_HEADER + name_bytes + 7) & !7; // 8 字节对齐
        let start = buf.len();
        buf.extend_from_slice(&(rec_len as u32).to_le_bytes()); // RecordLength
        buf.extend_from_slice(&2u16.to_le_bytes()); // MajorVersion
        buf.extend_from_slice(&0u16.to_le_bytes()); // MinorVersion
        buf.extend_from_slice(&frn.to_le_bytes()); // FileReferenceNumber
        buf.extend_from_slice(&parent.to_le_bytes()); // ParentFileReferenceNumber
        buf.extend_from_slice(&0i64.to_le_bytes()); // Usn
        buf.extend_from_slice(&0i64.to_le_bytes()); // TimeStamp
        buf.extend_from_slice(&0u32.to_le_bytes()); // Reason
        buf.extend_from_slice(&0u32.to_le_bytes()); // SourceInfo
        buf.extend_from_slice(&0u32.to_le_bytes()); // SecurityId
        buf.extend_from_slice(&attrs.to_le_bytes()); // FileAttributes
        buf.extend_from_slice(&(name_bytes as u16).to_le_bytes()); // FileNameLength
        buf.extend_from_slice(&(USN_RECORD_HEADER as u16).to_le_bytes()); // FileNameOffset
        for u in &units {
            buf.extend_from_slice(&u.to_le_bytes());
        }
        while buf.len() < start + rec_len {
            buf.push(0);
        }
    }

    #[test]
    fn parses_usn_buffer_and_builds_tree() {
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(&99u64.to_le_bytes()); // 前 8 字节：下一次枚举起点
        push_rec(&mut buf, ROOT_FILE_REFERENCE, ROOT_FILE_REFERENCE, 0x10, ".");
        push_rec(&mut buf, 100, ROOT_FILE_REFERENCE, 0x10, "Users");
        push_rec(&mut buf, 101, 100, 0x10, "g3810");
        push_rec(&mut buf, 102, 101, 0x20, "报告.docx");
        push_rec(&mut buf, 103, ROOT_FILE_REFERENCE, 0x30, "$MFT"); // 应被隐藏
        // 带序列号高位、超出 48 位的 FRN 也要能正确掩码
        push_rec(&mut buf, 200 | (7u64 << 48), 100 | (1u64 << 48), 0x20, "notes.txt");

        let bytes = buf.len();
        let mut recs = Vec::new();
        parse_usn_buffer(&buf, bytes, &mut recs);
        assert_eq!(recs.len(), 5);

        let idx = Index::from_records("C:", recs);
        let find = |n: &str| idx.names.iter().position(|x| x == n).unwrap();

        let doc = find("报告.docx");
        assert_eq!(idx.path_of(doc), r"C:\Users\g3810\报告.docx");
        assert!(!idx.is_dir(doc));

        let users = find("Users");
        assert_eq!(idx.path_of(users), r"C:\Users");
        assert!(idx.is_dir(users));

        // 父目录里的硬链接（同 FRN、不同名字）路径仍正确
        let notes = find("notes.txt");
        assert_eq!(idx.path_of(notes), r"C:\Users\notes.txt");

        assert!(idx.names.iter().all(|n| n != "$MFT"));
    }
}