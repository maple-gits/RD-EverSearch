# -*- coding: utf-8 -*-
"""从章鱼 FIND 母版生成 RD-EverSearch 应用图标（ICO + 预览 PNG）与 PE 资源对象。

母版：packaging/RD-EverSearch-icon-master.png（1024×1024 RGBA，已带透明圆角和透明外边距）
无需 windres：直接输出只含 .rsrc 段的 COFF 目标文件，包含 RT_ICON 与 RT_GROUP_ICON，
供 GUI 可执行文件和安装程序嵌入自定义图标。
用法：python scripts/make_icon.py
"""
import io
import os
import struct
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PACK = os.path.join(ROOT, "packaging")
MASTER = os.path.join(PACK, "RD-EverSearch-icon-master.png")

# 图标在 Windows 资源管理器/任务栏/高 DPI 场景下需要覆盖的尺寸
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)


def load_master():
    """加载已选定的章鱼 FIND 图标母版（1024×1024，透明圆角底板）。"""
    if not os.path.exists(MASTER):
        raise FileNotFoundError(f"图标母版不存在：{MASTER}")
    master = Image.open(MASTER).convert("RGBA")
    if master.size != (1024, 1024):
        master = master.resize((1024, 1024), Image.LANCZOS)
    return master


def ico_entry_from_image(im, size):
    """生成 32bpp DIB 的 ICO 图像条目（BITMAPINFOHEADER + BGRA + AND mask）。"""
    resized = im.resize((size, size), Image.LANCZOS).convert("RGBA")
    pixels = resized.load()
    xor = bytearray()
    for y in range(size - 1, -1, -1):  # bottom-up
        for x in range(size):
            r, g, b, a = pixels[x, y]
            xor += bytes((b, g, r, a))
    # AND 掩码：alpha=0 的像素置 1（兼容旧式渲染）
    row_bytes = ((size + 31) // 32) * 4
    and_mask = bytearray()
    for y in range(size - 1, -1, -1):
        row = bytearray(row_bytes)
        for x in range(size):
            if pixels[x, y][3] == 0:
                row[x // 8] |= 0x80 >> (x % 8)
        and_mask += row
    header = struct.pack(
        "<IIIHHIIIIII",
        40,
        size,
        size * 2,
        1,
        32,
        0,
        len(xor) + len(and_mask),
        0,
        0,
        0,
        0,
    )
    return header + bytes(xor) + bytes(and_mask)


def png_entry(im, size):
    resized = im.resize((size, size), Image.LANCZOS)
    buf = io.BytesIO()
    resized.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def build_ico(master, sizes=ICO_SIZES):
    entries = []
    for s in sizes:
        if s >= 256:
            data = png_entry(master, s)
        else:
            data = ico_entry_from_image(master, s)
        entries.append((s, 32, data))
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    offset = 6 + 16 * len(entries)
    for s, bit, data in entries:
        w = 0 if s >= 256 else s
        h = 0 if s >= 256 else s
        out += struct.pack("<BBBBHHII", w, h, 0, 0, 1, bit, len(data), offset)
        offset += len(data)
    for _, _, data in entries:
        out += data
    return bytes(out), entries


def build_rsrc(entries):
    """构造 PE 资源段（RT_ICON + RT_GROUP_ICON），并返回 (bytes, relocs)。"""
    n = len(entries)
    root_off = 0
    root_size = 16 + 2 * 8
    icon_type_off = root_off + root_size
    icon_type_size = 16 + n * 8
    group_type_off = icon_type_off + icon_type_size
    group_type_size = 16 + 1 * 8
    icon_id_dirs_off = group_type_off + group_type_size
    icon_id_size = 16 + 1 * 8
    group_id_dir_off = icon_id_dirs_off + n * icon_id_size
    group_id_size = 16 + 1 * 8
    data_entries_off = group_id_dir_off + group_id_size
    n_data = n + 1  # n 个图标 + 1 个组
    blobs_off = data_entries_off + n_data * 16
    buf = bytearray(blobs_off)
    relocs = []

    def put_dir(off, ids):
        struct.pack_into("<IIHHHH", buf, off, 0, 0, 0, 0, 0, len(ids))
        for i, (rid, sub_off) in enumerate(ids):
            struct.pack_into("<II", buf, off + 16 + i * 8, rid, sub_off | 0x80000000)

    def put_leaf_dir(off, data_entry_off):
        struct.pack_into("<IIHHHH", buf, off, 0, 0, 0, 0, 0, 1)
        struct.pack_into("<II", buf, off + 16, 0, data_entry_off)

    def put_data_entry(off, rva_placeholder, size):
        struct.pack_into("<IIII", buf, off, rva_placeholder, size, 0, 0)

    def align4(b):
        while len(b) % 4:
            b.append(0)

    icon_type_entries = []
    for i in range(n):
        icon_id_dir_off = icon_id_dirs_off + i * icon_id_size
        data_entry_off = data_entries_off + i * 16
        put_leaf_dir(icon_id_dir_off, data_entry_off)
        icon_type_entries.append((i + 1, icon_id_dir_off))
    put_leaf_dir(group_id_dir_off, data_entries_off + n * 16)
    put_dir(root_off, [(3, icon_type_off), (14, group_type_off)])
    put_dir(icon_type_off, icon_type_entries)
    put_dir(group_type_off, [(1, group_id_dir_off)])

    for i, (s, bit, data) in enumerate(entries):
        align4(buf)
        blob_off = len(buf)
        buf += data
        entry_off = data_entries_off + i * 16
        put_data_entry(entry_off, blob_off, len(data))
        relocs.append((entry_off, blob_off))

    align4(buf)
    group_blob = len(buf)
    group = bytearray(struct.pack("<HHH", 0, 1, n))
    for i, (s, bit, data) in enumerate(entries):
        w = 0 if s >= 256 else s
        h = 0 if s >= 256 else s
        group += struct.pack("<BBBBHHIH", w, h, 0, 0, 1, bit, len(data), i + 1)
    buf += group
    entry_off = data_entries_off + n * 16
    put_data_entry(entry_off, group_blob, len(group))
    relocs.append((entry_off, group_blob))
    align4(buf)
    return bytes(buf), relocs


def build_coff(rsrc, relocs):
    """写一个最小 COFF 目标文件：.rsrc 段 + 指向段首符号的 ADDR32NB 重定位。"""
    header_size = 20
    sec_hdr_size = 40
    raw_ptr = header_size + sec_hdr_size
    raw = bytearray(rsrc)
    while len(raw) % 4:
        raw.append(0)
    reloc_ptr = raw_ptr + len(raw)
    reloc_bytes = bytearray()
    for field_off, blob_off in relocs:
        reloc_bytes += struct.pack("<IIH", field_off, 0, 3)
    while len(reloc_bytes) % 4:
        reloc_bytes.append(0)
    sym_ptr = reloc_ptr + len(reloc_bytes)
    nsyms = 2
    out = bytearray()
    out += struct.pack("<HHIIIHH", 0x8664, 1, 0, sym_ptr, nsyms, 0, 0)
    out += struct.pack(
        "<8sIIIIIIHHI",
        b".rsrc\x00\x00\x00",
        0,
        0,
        len(rsrc),
        raw_ptr,
        reloc_ptr,
        0,
        len(relocs),
        0,
        0x40200040,
    )
    out += raw
    out += reloc_bytes
    out += struct.pack("<8sIhHBB", b".rsrc\x00\x00\x00", 0, 1, 0, 3, 1)
    out += struct.pack("<IHHI", len(rsrc), len(relocs), 0, 0)
    out += struct.pack("<HBBBB", 0, 0, 0, 0, 0)
    return bytes(out)


def main():
    master = load_master()
    preview = os.path.join(PACK, "RD-EverSearch-icon-preview.png")
    master.resize((512, 512), Image.LANCZOS).save(preview)

    ico, entries = build_ico(master)
    ico_path = os.path.join(PACK, "RD-EverSearch.ico")
    with open(ico_path, "wb") as f:
        f.write(ico)

    rsrc, relocs = build_rsrc(entries)
    obj = build_coff(rsrc, relocs)
    obj_path = os.path.join(PACK, "RD-EverSearch.ico.obj")
    with open(obj_path, "wb") as f:
        f.write(obj)
    print(f"icon: {ico_path} ({len(ico)} B), obj: {obj_path} ({len(obj)} B), entries={len(entries)}")


if __name__ == "__main__":
    main()
