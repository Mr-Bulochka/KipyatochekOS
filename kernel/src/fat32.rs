// Файловая система FAT32: чтение BPB, FAT, каталогов (включая LFN),
// чтение и запись файлов, удаление файлов, подсчёт свободного места.
// Работает поверх драйвера ATA PIO (сектора по 512 байт).

use crate::ata;
use crate::kprintln;

const SECTOR: usize = 512;
const ATTR_VOLUME_ID: u8 = 0x08;
const ATTR_DIRECTORY: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const ATTR_LFN: u8 = 0x0F;

const FAT_EOC: u32 = 0x0FFF_FFFF;
const FAT_EOC_MIN: u32 = 0x0FFF_FFF8;
const FAT_BAD: u32 = 0x0FFF_FFF7;

#[derive(Clone, Copy)]
pub struct Fat32 {
    pub mounted: bool,
    pub drive: usize,
    pub part_lba: u32,
    pub sectors_per_cluster: u8,
    pub reserved: u16,
    pub num_fats: u8,
    pub fat_size: u32,
    pub total_sectors: u32,
    pub root_cluster: u32,
    pub data_start: u32,
    pub cluster_count: u32,
    pub fsinfo_sector: u16,
    pub label: [u8; 11],
    pub label_len: usize,
}

impl Fat32 {
    const fn empty() -> Self {
        Self {
            mounted: false,
            drive: 0,
            part_lba: 0,
            sectors_per_cluster: 1,
            reserved: 0,
            num_fats: 0,
            fat_size: 0,
            total_sectors: 0,
            root_cluster: 2,
            data_start: 0,
            cluster_count: 0,
            fsinfo_sector: 0,
            label: [0; 11],
            label_len: 0,
        }
    }

    pub fn label_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.label[..self.label_len]) }
    }

    pub fn cluster_bytes(&self) -> u32 {
        self.sectors_per_cluster as u32 * SECTOR as u32
    }

    pub fn volume_bytes(&self) -> u64 {
        self.total_sectors as u64 * SECTOR as u64
    }
}

#[derive(Clone, Copy)]
pub struct DirEntry {
    pub name: [u8; 256],
    pub name_len: usize,
    pub short_name: [u8; 11],
    pub is_dir: bool,
    pub size: u32,
    pub first_cluster: u32,
    pub entry_lba: u32,
    pub entry_off: usize,
}

impl DirEntry {
    pub const fn empty() -> Self {
        Self {
            name: [0; 256],
            name_len: 0,
            short_name: [b' '; 11],
            is_dir: false,
            size: 0,
            first_cluster: 0,
            entry_lba: 0,
            entry_off: 0,
        }
    }

    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }
}

#[derive(Clone, Copy)]
pub struct NodeInfo {
    pub is_dir: bool,
    pub size: u32,
    pub first_cluster: u32,
}

pub struct DfInfo {
    pub total_clusters: u32,
    pub free_clusters: u32,
    pub cluster_bytes: u32,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
}

static mut FS: Fat32 = Fat32::empty();

static mut FAT_CACHE_LBA: u32 = 0xFFFF_FFFF;
static mut FAT_CACHE_BUF: [u8; SECTOR] = [0; SECTOR];
static mut FAT_CACHE_VALID: bool = false;
static mut FREE_CACHE: u32 = 0xFFFF_FFFF;

pub fn fs() -> &'static Fat32 {
    unsafe { &*core::ptr::addr_of!(FS) }
}

pub fn is_mounted() -> bool {
    fs().mounted
}

fn set_fs(f: Fat32) {
    unsafe {
        *core::ptr::addr_of_mut!(FS) = f;
    }
}

fn rd16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn wr16(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn wr32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn read_abs(lba: u32, buf: &mut [u8; SECTOR]) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let abs = f.part_lba.checked_add(lba).ok_or("LBA overflow")?;
    ata::read_sector(f.drive, abs, buf)
}

fn write_abs(lba: u32, buf: &[u8; SECTOR]) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let abs = f.part_lba.checked_add(lba).ok_or("LBA overflow")?;
    ata::write_sector(f.drive, abs, buf)
}

fn cluster_lba(c: u32) -> Result<u32, &'static str> {
    let f = fs();
    if c < 2 || c >= f.cluster_count + 2 {
        return Err("bad cluster number");
    }
    let off = (c - 2)
        .checked_mul(f.sectors_per_cluster as u32)
        .ok_or("cluster offset overflow")?;
    f.data_start.checked_add(off).ok_or("LBA overflow")
}

fn invalidate_fat_cache() {
    unsafe {
        *core::ptr::addr_of_mut!(FAT_CACHE_VALID) = false;
        *core::ptr::addr_of_mut!(FAT_CACHE_LBA) = 0xFFFF_FFFF;
    }
}

fn invalidate_free_cache() {
    unsafe {
        *core::ptr::addr_of_mut!(FREE_CACHE) = 0xFFFF_FFFF;
    }
}

fn fat_sector_lba(cluster: u32) -> Result<(u32, usize), &'static str> {
    let f = fs();
    let byte_off = cluster.checked_mul(4).ok_or("FAT offset overflow")?;
    let sec = byte_off / SECTOR as u32;
    let off = (byte_off % SECTOR as u32) as usize;
    if sec >= f.fat_size {
        return Err("cluster outside FAT");
    }
    Ok((f.reserved as u32 + sec, off))
}

fn read_fat_entry(cluster: u32) -> Result<u32, &'static str> {
    let (lba, off) = fat_sector_lba(cluster)?;
    unsafe {
        let valid = *core::ptr::addr_of!(FAT_CACHE_VALID);
        let cached_lba = *core::ptr::addr_of!(FAT_CACHE_LBA);
        if !valid || cached_lba != lba {
            let buf = &mut *core::ptr::addr_of_mut!(FAT_CACHE_BUF);
            read_abs(lba, buf)?;
            *core::ptr::addr_of_mut!(FAT_CACHE_LBA) = lba;
            *core::ptr::addr_of_mut!(FAT_CACHE_VALID) = true;
        }
        let buf = &*core::ptr::addr_of!(FAT_CACHE_BUF);
        Ok(rd32(buf, off) & 0x0FFF_FFFF)
    }
}

fn write_fat_entry(cluster: u32, value: u32) -> Result<(), &'static str> {
    let f = fs();
    let (lba, off) = fat_sector_lba(cluster)?;
    let mut buf = [0u8; SECTOR];
    read_abs(lba, &mut buf)?;
    let old = rd32(&buf, off);
    let new = (old & 0xF000_0000) | (value & 0x0FFF_FFFF);
    wr32(&mut buf, off, new);
    for i in 0..f.num_fats as u32 {
        let copy_lba = lba + i * f.fat_size;
        write_abs(copy_lba, &buf)?;
    }
    unsafe {
        let cache = &mut *core::ptr::addr_of_mut!(FAT_CACHE_BUF);
        cache.copy_from_slice(&buf);
        *core::ptr::addr_of_mut!(FAT_CACHE_LBA) = lba;
        *core::ptr::addr_of_mut!(FAT_CACHE_VALID) = true;
    }
    Ok(())
}

fn next_cluster(c: u32) -> Result<Option<u32>, &'static str> {
    let f = fs();
    let e = read_fat_entry(c)?;
    if e >= FAT_EOC_MIN {
        return Ok(None);
    }
    if e == 0 || e == FAT_BAD || e >= f.cluster_count + 2 {
        return Err("bad cluster chain");
    }
    Ok(Some(e))
}

fn free_chain(mut c: u32) -> Result<(), &'static str> {
    let f = fs();
    let mut guard = 0u32;
    while c != 0 {
        if c < 2 || c >= f.cluster_count + 2 {
            return Err("bad cluster in chain");
        }
        let next = read_fat_entry(c)?;
        write_fat_entry(c, 0)?;
        if next >= FAT_EOC_MIN || next == 0 || next == FAT_BAD {
            break;
        }
        c = next;
        guard += 1;
        if guard > f.cluster_count {
            return Err("cluster chain loop");
        }
    }
    Ok(())
}

fn alloc_cluster() -> Result<u32, &'static str> {
    let f = fs();
    let total = f.cluster_count + 2;
    let mut fat_sec = 0u32;
    while fat_sec < f.fat_size {
        let mut buf = [0u8; SECTOR];
        read_abs(f.reserved as u32 + fat_sec, &mut buf)?;
        for idx in 0..128usize {
            let cluster = fat_sec * 128 + idx as u32;
            if cluster < 2 {
                continue;
            }
            if cluster >= total {
                break;
            }
            if rd32(&buf, idx * 4) & 0x0FFF_FFFF == 0 {
                write_fat_entry(cluster, FAT_EOC)?;
                invalidate_free_cache();
                return Ok(cluster);
            }
        }
        fat_sec += 1;
    }
    Err("disk full")
}

fn free_clusters() -> Result<u32, &'static str> {
    let f = fs();
    unsafe {
        let cached = *core::ptr::addr_of!(FREE_CACHE);
        if cached != 0xFFFF_FFFF {
            return Ok(cached);
        }
    }
    // Сначала пробуем FSInfo, если там записано достоверное число.
    if f.fsinfo_sector != 0 && f.fsinfo_sector < f.reserved {
        let mut buf = [0u8; SECTOR];
        if read_abs(f.fsinfo_sector as u32, &mut buf).is_ok()
            && rd32(&buf, 0) == 0x4161_5252
            && rd32(&buf, 484) == 0x6141_7272
            && rd32(&buf, 508) == 0xAA55_0000
        {
            let free = rd32(&buf, 488);
            if free != 0xFFFF_FFFF && free <= f.cluster_count {
                unsafe {
                    *core::ptr::addr_of_mut!(FREE_CACHE) = free;
                }
                return Ok(free);
            }
        }
    }
    // Иначе считаем свободные кластеры по первой копии FAT.
    let total = f.cluster_count + 2;
    let mut free = 0u32;
    for fat_sec in 0..f.fat_size {
        let mut buf = [0u8; SECTOR];
        read_abs(f.reserved as u32 + fat_sec, &mut buf)?;
        for idx in 0..128usize {
            let cluster = fat_sec * 128 + idx as u32;
            if cluster < 2 {
                continue;
            }
            if cluster >= total {
                break;
            }
            if rd32(&buf, idx * 4) & 0x0FFF_FFFF == 0 {
                free += 1;
            }
        }
    }
    unsafe {
        *core::ptr::addr_of_mut!(FREE_CACHE) = free;
    }
    Ok(free)
}

fn mark_fsinfo_unknown() -> Result<(), &'static str> {
    let f = fs();
    if f.fsinfo_sector == 0 || f.fsinfo_sector >= f.reserved {
        return Ok(());
    }
    let mut buf = [0u8; SECTOR];
    read_abs(f.fsinfo_sector as u32, &mut buf)?;
    if rd32(&buf, 0) != 0x4161_5252
        || rd32(&buf, 484) != 0x6141_7272
        || rd32(&buf, 508) != 0xAA55_0000
    {
        return Ok(());
    }
    wr32(&mut buf, 488, 0xFFFF_FFFF);
    wr32(&mut buf, 492, 0xFFFF_FFFF);
    write_abs(f.fsinfo_sector as u32, &buf)
}

fn short_name_checksum(name: &[u8; 11]) -> u8 {
    let mut sum = 0u8;
    for &b in name {
        sum = ((sum & 1) << 7).wrapping_add(sum >> 1).wrapping_add(b);
    }
    sum
}

fn format_short_name(short: &[u8; 11], nt_flags: u8, out: &mut [u8; 256]) -> usize {
    let mut base = [0u8; 8];
    base.copy_from_slice(&short[0..8]);
    if base[0] == 0x05 {
        base[0] = 0xE5;
    }
    let mut ext = [0u8; 3];
    ext.copy_from_slice(&short[8..11]);
    let mut blen = 8usize;
    while blen > 0 && (base[blen - 1] == b' ' || base[blen - 1] == 0) {
        blen -= 1;
    }
    let mut elen = 3usize;
    while elen > 0 && (ext[elen - 1] == b' ' || ext[elen - 1] == 0) {
        elen -= 1;
    }
    let lower_base = nt_flags & 0x08 != 0;
    let lower_ext = nt_flags & 0x10 != 0;
    let mut len = 0usize;
    for i in 0..blen {
        let mut c = base[i];
        if lower_base && c.is_ascii_uppercase() {
            c = c.to_ascii_lowercase();
        }
        if len < out.len() {
            out[len] = c;
            len += 1;
        }
    }
    if elen > 0 {
        if len < out.len() {
            out[len] = b'.';
            len += 1;
        }
        for i in 0..elen {
            let mut c = ext[i];
            if lower_ext && c.is_ascii_uppercase() {
                c = c.to_ascii_lowercase();
            }
            if len < out.len() {
                out[len] = c;
                len += 1;
            }
        }
    }
    len
}

fn utf16_to_utf8(units: &[u16], out: &mut [u8; 256]) -> usize {
    let mut len = 0usize;
    let mut i = 0usize;
    while i < units.len() {
        let u = units[i];
        let cp: u32;
        if (0xD800..=0xDBFF).contains(&u)
            && i + 1 < units.len()
            && (0xDC00..=0xDFFF).contains(&units[i + 1])
        {
            cp = 0x10000 + (((u as u32 - 0xD800) << 10) | (units[i + 1] as u32 - 0xDC00));
            i += 2;
        } else {
            cp = u as u32;
            i += 1;
        }
        if cp < 0x80 {
            if len < out.len() {
                out[len] = cp as u8;
                len += 1;
            }
        } else if cp < 0x800 {
            if len + 2 <= out.len() {
                out[len] = 0xC0 | (cp >> 6) as u8;
                out[len + 1] = 0x80 | (cp & 0x3F) as u8;
                len += 2;
            }
        } else if cp < 0x10000 {
            if len + 3 <= out.len() {
                out[len] = 0xE0 | (cp >> 12) as u8;
                out[len + 1] = 0x80 | ((cp >> 6) & 0x3F) as u8;
                out[len + 2] = 0x80 | (cp & 0x3F) as u8;
                len += 3;
            }
        } else if len + 4 <= out.len() {
            out[len] = 0xF0 | (cp >> 18) as u8;
            out[len + 1] = 0x80 | ((cp >> 12) & 0x3F) as u8;
            out[len + 2] = 0x80 | ((cp >> 6) & 0x3F) as u8;
            out[len + 3] = 0x80 | (cp & 0x3F) as u8;
            len += 4;
        }
    }
    len
}

fn utf8_to_utf16(s: &str, out: &mut [u16; 260]) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut len = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        let cp: u32;
        if b < 0x80 {
            cp = b as u32;
            i += 1;
        } else if b & 0xE0 == 0xC0 && i + 1 < bytes.len() {
            cp = (((b & 0x1F) as u32) << 6) | (bytes[i + 1] & 0x3F) as u32;
            i += 2;
        } else if b & 0xF0 == 0xE0 && i + 2 < bytes.len() {
            cp = (((b & 0x0F) as u32) << 12)
                | (((bytes[i + 1] & 0x3F) as u32) << 6)
                | (bytes[i + 2] & 0x3F) as u32;
            i += 3;
        } else if b & 0xF8 == 0xF0 && i + 3 < bytes.len() {
            cp = (((b & 0x07) as u32) << 18)
                | (((bytes[i + 1] & 0x3F) as u32) << 12)
                | (((bytes[i + 2] & 0x3F) as u32) << 6)
                | (bytes[i + 3] & 0x3F) as u32;
            i += 4;
        } else {
            cp = b as u32;
            i += 1;
        }
        if cp < 0x10000 {
            if len < out.len() {
                out[len] = cp as u16;
                len += 1;
            }
        } else {
            let v = cp - 0x10000;
            if len + 2 <= out.len() {
                out[len] = 0xD800 + (v >> 10) as u16;
                out[len + 1] = 0xDC00 + (v & 0x3FF) as u16;
                len += 2;
            }
        }
    }
    len
}

fn name_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if !a[i].eq_ignore_ascii_case(&b[i]) {
            return false;
        }
    }
    true
}

fn scan_dir<F: FnMut(&DirEntry) -> bool>(
    dir_cluster: u32,
    f: &mut F,
) -> Result<(), &'static str> {
    let fs = fs();
    let mut cluster = dir_cluster;
    let mut guard = 0u32;
    let mut lfn_units = [0u16; 260];
    let mut lfn_expected = 0u8;
    let mut lfn_checksum = 0u8;
    let mut lfn_active = false;

    loop {
        let base_lba = cluster_lba(cluster)?;
        for sec in 0..fs.sectors_per_cluster as u32 {
            let mut buf = [0u8; SECTOR];
            read_abs(base_lba + sec, &mut buf)?;
            for idx in 0..16usize {
                let e = &buf[idx * 32..idx * 32 + 32];
                let first = e[0];
                if first == 0x00 {
                    return Ok(());
                }
                if first == 0xE5 {
                    lfn_active = false;
                    continue;
                }
                let attr = e[11];
                if attr & 0x3F == ATTR_LFN {
                    let seq = first & 0x1F;
                    if first & 0x40 != 0 {
                        lfn_units = [0u16; 260];
                        lfn_expected = seq;
                        lfn_checksum = e[13];
                        lfn_active = true;
                    }
                    if lfn_active
                        && seq == lfn_expected
                        && e[13] == lfn_checksum
                        && seq >= 1
                        && seq <= 20
                    {
                        let base = (seq as usize - 1) * 13;
                        let mut chars = [0u16; 13];
                        for i in 0..5 {
                            chars[i] = rd16(e, 1 + i * 2);
                        }
                        for i in 0..6 {
                            chars[5 + i] = rd16(e, 14 + i * 2);
                        }
                        for i in 0..2 {
                            chars[11 + i] = rd16(e, 28 + i * 2);
                        }
                        for i in 0..13 {
                            lfn_units[base + i] = chars[i];
                        }
                        lfn_expected = if seq > 1 { seq - 1 } else { 0 };
                    } else {
                        lfn_active = false;
                    }
                    continue;
                }

                let mut short = [0u8; 11];
                short.copy_from_slice(&e[0..11]);
                let checksum = short_name_checksum(&short);
                let mut name = [0u8; 256];
                let mut name_len = 0usize;
                if lfn_active && lfn_expected == 0 && lfn_checksum == checksum {
                    let mut units_len = 0usize;
                    for i in 0..260 {
                        if lfn_units[i] == 0 || lfn_units[i] == 0xFFFF {
                            break;
                        }
                        units_len += 1;
                    }
                    name_len = utf16_to_utf8(&lfn_units[..units_len], &mut name);
                }
                lfn_active = false;
                if name_len == 0 {
                    name_len = format_short_name(&short, e[12], &mut name);
                }
                if attr & ATTR_VOLUME_ID != 0 && attr & ATTR_DIRECTORY == 0 {
                    continue;
                }
                if (name_len == 1 && name[0] == b'.')
                    || (name_len == 2 && name[0] == b'.' && name[1] == b'.')
                {
                    continue;
                }
                let is_dir = attr & ATTR_DIRECTORY != 0;
                let first_cluster =
                    ((rd16(e, 20) as u32) << 16) | rd16(e, 26) as u32;
                let size = rd32(e, 28);
                let entry = DirEntry {
                    name,
                    name_len,
                    short_name: short,
                    is_dir,
                    size,
                    first_cluster,
                    entry_lba: base_lba + sec,
                    entry_off: idx * 32,
                };
                if !f(&entry) {
                    return Ok(());
                }
            }
        }
        match next_cluster(cluster)? {
            Some(c) => cluster = c,
            None => break,
        }
        guard += 1;
        if guard > fs.cluster_count {
            return Err("directory chain loop");
        }
    }
    Ok(())
}

fn find_in_dir(dir_cluster: u32, name: &str) -> Result<Option<DirEntry>, &'static str> {
    let mut found: Option<DirEntry> = None;
    scan_dir(dir_cluster, &mut |e| {
        if name_eq(e.name_str().as_bytes(), name.as_bytes()) {
            found = Some(*e);
            return false;
        }
        true
    })?;
    Ok(found)
}

fn find_by_short_name(
    dir_cluster: u32,
    short: &[u8; 11],
) -> Result<Option<DirEntry>, &'static str> {
    let mut found: Option<DirEntry> = None;
    scan_dir(dir_cluster, &mut |e| {
        if &e.short_name == short {
            found = Some(*e);
            return false;
        }
        true
    })?;
    Ok(found)
}

fn root_info() -> NodeInfo {
    let f = fs();
    NodeInfo {
        is_dir: true,
        size: 0,
        first_cluster: f.root_cluster,
    }
}

fn dir_info(cluster: u32) -> NodeInfo {
    NodeInfo {
        is_dir: true,
        size: 0,
        first_cluster: cluster,
    }
}

/// Разбирает путь внутри FAT32 (без префикса /disk) и возвращает информацию об узле.
pub fn resolve(path: &str) -> Result<NodeInfo, &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let trailing_slash = path.ends_with('/');
    let mut stack = [0u32; 32];
    let mut depth = 0usize;
    stack[0] = f.root_cluster;
    let mut cur = f.root_cluster;
    let mut cur_info = root_info();
    let mut any = false;

    for comp in path.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        any = true;
        if comp == ".." {
            if depth > 0 {
                depth -= 1;
            }
            cur = stack[depth];
            cur_info = dir_info(cur);
            continue;
        }
        if !cur_info.is_dir {
            return Err("not a directory");
        }
        let child = find_in_dir(cur, comp)?;
        match child {
            Some(e) => {
                let is_dir = e.is_dir;
                let first_cluster = e.first_cluster;
                cur_info = NodeInfo {
                    is_dir,
                    size: e.size,
                    first_cluster,
                };
                if is_dir {
                    if depth + 1 >= stack.len() {
                        return Err("path too deep");
                    }
                    depth += 1;
                    stack[depth] = if first_cluster == 0 {
                        f.root_cluster
                    } else {
                        first_cluster
                    };
                    cur = stack[depth];
                }
            }
            None => return Err("no such file or directory"),
        }
    }
    if !any {
        return Ok(root_info());
    }
    if trailing_slash && !cur_info.is_dir {
        return Err("not a directory");
    }
    Ok(cur_info)
}

/// Перечисляет содержимое каталога (без . и ..).
pub fn list_dir(path: &str, out: &mut [DirEntry]) -> Result<usize, &'static str> {
    let node = resolve(path)?;
    if !node.is_dir {
        return Err("not a directory");
    }
    let mut n = 0usize;
    scan_dir(node.first_cluster, &mut |e| {
        if n < out.len() {
            out[n] = *e;
            n += 1;
        }
        true
    })?;
    Ok(n)
}

/// Читает файл целиком в буфер. Возвращает число прочитанных байт.
pub fn read_file(path: &str, buf: &mut [u8]) -> Result<usize, &'static str> {
    let node = resolve(path)?;
    if node.is_dir {
        return Err("is a directory");
    }
    let size = node.size as usize;
    if size > buf.len() {
        return Err("file too large");
    }
    if size == 0 || node.first_cluster == 0 {
        return Ok(0);
    }
    let f = fs();
    let mut cluster = node.first_cluster;
    let mut written = 0usize;
    let mut guard = 0u32;
    while written < size {
        if cluster < 2 || cluster >= f.cluster_count + 2 {
            return Err("bad cluster in file");
        }
        let base_lba = cluster_lba(cluster)?;
        for sec in 0..f.sectors_per_cluster as u32 {
            if written >= size {
                break;
            }
            let mut sbuf = [0u8; SECTOR];
            read_abs(base_lba + sec, &mut sbuf)?;
            let take = (size - written).min(SECTOR);
            buf[written..written + take].copy_from_slice(&sbuf[..take]);
            written += take;
        }
        if written >= size {
            break;
        }
        match next_cluster(cluster)? {
            Some(c) => cluster = c,
            None => return Err("truncated file"),
        }
        guard += 1;
        if guard > f.cluster_count {
            return Err("cluster chain loop");
        }
    }
    Ok(written)
}

fn short_char(b: u8) -> Option<u8> {
    if b.is_ascii_alphanumeric() {
        return Some(b.to_ascii_uppercase());
    }
    match b {
        b'$' | b'%' | b'\'' | b'-' | b'_' | b'@' | b'~' | b'`' | b'!' | b'(' | b')'
        | b'{' | b'}' | b'^' | b'#' | b'&' => Some(b),
        _ => None,
    }
}

fn try_short_name(name: &str) -> Option<([u8; 11], u8, bool)> {
    if name.is_empty() || name.len() > 12 {
        return None;
    }
    let (base_str, ext_str) = match name.rfind('.') {
        Some(pos) => {
            if pos == 0 {
                return None;
            }
            (&name[..pos], &name[pos + 1..])
        }
        None => (name, ""),
    };
    if base_str.is_empty() || base_str.len() > 8 || ext_str.len() > 3 {
        return None;
    }
    if ext_str.contains('.') {
        return None;
    }
    let mut base = [b' '; 8];
    let mut ext = [b' '; 3];
    let mut base_lower = false;
    let mut base_upper = false;
    let mut ext_lower = false;
    let mut ext_upper = false;
    for (i, b) in base_str.bytes().enumerate() {
        if b.is_ascii_lowercase() {
            base_lower = true;
        }
        if b.is_ascii_uppercase() {
            base_upper = true;
        }
        base[i] = short_char(b)?;
    }
    for (i, b) in ext_str.bytes().enumerate() {
        if b.is_ascii_lowercase() {
            ext_lower = true;
        }
        if b.is_ascii_uppercase() {
            ext_upper = true;
        }
        ext[i] = short_char(b)?;
    }
    let mut flags = 0u8;
    let mut needs_lfn = false;
    if base_lower && base_upper {
        needs_lfn = true;
    } else if base_lower {
        flags |= 0x08;
    }
    if ext_lower && ext_upper {
        needs_lfn = true;
    } else if ext_lower {
        flags |= 0x10;
    }
    let mut short = [b' '; 11];
    short[0..8].copy_from_slice(&base);
    short[8..11].copy_from_slice(&ext);
    Some((short, flags, needs_lfn))
}

fn make_tail(n: u32, out: &mut [u8; 8]) -> usize {
    let mut digits = [0u8; 8];
    let mut dlen = 0usize;
    let mut v = n;
    while v > 0 {
        digits[dlen] = b'0' + (v % 10) as u8;
        dlen += 1;
        v /= 10;
    }
    out[0] = b'~';
    for i in 0..dlen {
        out[1 + i] = digits[dlen - 1 - i];
    }
    1 + dlen
}

fn make_short_name(
    parent_cluster: u32,
    name: &str,
) -> Result<([u8; 11], u8, bool), &'static str> {
    if let Some((short, flags, needs_lfn)) = try_short_name(name) {
        if !needs_lfn && find_by_short_name(parent_cluster, &short)?.is_none() {
            return Ok((short, flags, false));
        }
    }
    let (name_base, name_ext) = match name.rfind('.') {
        Some(pos) if pos > 0 => (&name[..pos], &name[pos + 1..]),
        _ => (name, ""),
    };
    let mut base = [b' '; 8];
    let mut blen = 0usize;
    for b in name_base.bytes() {
        if blen >= 6 {
            break;
        }
        if let Some(c) = short_char(b) {
            base[blen] = c;
            blen += 1;
        }
    }
    if blen == 0 {
        base[0] = b'F';
        base[1] = b'I';
        base[2] = b'L';
        base[3] = b'E';
        blen = 4;
    }
    let mut ext = [b' '; 3];
    let mut elen = 0usize;
    for b in name_ext.bytes() {
        if elen >= 3 {
            break;
        }
        if let Some(c) = short_char(b) {
            ext[elen] = c;
            elen += 1;
        }
    }
    for n in 1..=9999u32 {
        let mut tail = [0u8; 8];
        let tlen = make_tail(n, &mut tail);
        if blen + tlen > 8 {
            continue;
        }
        let mut cand = [b' '; 11];
        cand[..blen].copy_from_slice(&base[..blen]);
        cand[blen..blen + tlen].copy_from_slice(&tail[..tlen]);
        cand[8..11].copy_from_slice(&ext);
        if find_by_short_name(parent_cluster, &cand)?.is_none() {
            return Ok((cand, 0, true));
        }
    }
    Err("no free short names")
}

fn write_dir_slot(cluster: u32, slot: usize, entry: &[u8; 32]) -> Result<(), &'static str> {
    let f = fs();
    let byte_off = slot * 32;
    let sec = (byte_off / SECTOR) as u32;
    let off = byte_off % SECTOR;
    if sec >= f.sectors_per_cluster as u32 {
        return Err("directory slot out of cluster");
    }
    let lba = cluster_lba(cluster)? + sec;
    let mut buf = [0u8; SECTOR];
    read_abs(lba, &mut buf)?;
    buf[off..off + 32].copy_from_slice(entry);
    write_abs(lba, &buf)
}

fn find_free_slots(
    dir_cluster: u32,
    slots_needed: usize,
) -> Result<(u32, usize), &'static str> {
    let f = fs();
    let mut cluster = dir_cluster;
    let mut guard = 0u32;
    loop {
        let base_lba = cluster_lba(cluster)?;
        let mut run_start = 0usize;
        let mut run_len = 0usize;
        let mut slot = 0usize;
        for sec in 0..f.sectors_per_cluster as u32 {
            let mut buf = [0u8; SECTOR];
            read_abs(base_lba + sec, &mut buf)?;
            for i in 0..16usize {
                let first = buf[i * 32];
                if first == 0x00 || first == 0xE5 {
                    if run_len == 0 {
                        run_start = slot;
                    }
                    run_len += 1;
                    if run_len >= slots_needed {
                        return Ok((cluster, run_start));
                    }
                } else {
                    run_len = 0;
                }
                slot += 1;
            }
        }
        match next_cluster(cluster)? {
            Some(c) => cluster = c,
            None => break,
        }
        guard += 1;
        if guard > f.cluster_count {
            return Err("directory chain loop");
        }
    }
    // В существующих кластерах места нет — добавляем новый кластер в конец каталога.
    let new_cluster = alloc_cluster()?;
    let mut last = dir_cluster;
    let mut guard2 = 0u32;
    loop {
        match next_cluster(last)? {
            Some(c) => {
                last = c;
                guard2 += 1;
                if guard2 > f.cluster_count {
                    return Err("directory chain loop");
                }
            }
            None => break,
        }
    }
    write_fat_entry(last, new_cluster)?;
    let base_lba = cluster_lba(new_cluster)?;
    let zero = [0u8; SECTOR];
    for sec in 0..f.sectors_per_cluster as u32 {
        write_abs(base_lba + sec, &zero)?;
    }
    Ok((new_cluster, 0))
}

fn write_new_dir_entry(
    parent_cluster: u32,
    short_name: &[u8; 11],
    nt_flags: u8,
    lfn_units: &[u16],
    first_cluster: u32,
    size: u32,
    attr: u8,
) -> Result<(), &'static str> {
    let lfn_count = if lfn_units.is_empty() {
        0usize
    } else {
        (lfn_units.len() + 12) / 13
    };
    if lfn_count > 20 {
        return Err("name too long");
    }
    let slots_needed = lfn_count + 1;
    let (cluster, start_slot) = find_free_slots(parent_cluster, slots_needed)?;
    let checksum = short_name_checksum(short_name);
    for k in 0..lfn_count {
        let seq_num = lfn_count - k;
        let mut entry = [0u8; 32];
        entry[0] = (seq_num as u8) | if seq_num == lfn_count { 0x40 } else { 0 };
        entry[11] = ATTR_LFN;
        entry[12] = 0;
        entry[13] = checksum;
        entry[26] = 0;
        entry[27] = 0;
        let mut chars = [0xFFFFu16; 13];
        let base = (seq_num - 1) * 13;
        for j in 0..13 {
            let idx = base + j;
            if idx < lfn_units.len() {
                chars[j] = lfn_units[idx];
            } else if idx == lfn_units.len() {
                chars[j] = 0x0000;
            } else {
                chars[j] = 0xFFFF;
            }
        }
        for j in 0..5 {
            wr16(&mut entry, 1 + j * 2, chars[j]);
        }
        for j in 0..6 {
            wr16(&mut entry, 14 + j * 2, chars[5 + j]);
        }
        for j in 0..2 {
            wr16(&mut entry, 28 + j * 2, chars[11 + j]);
        }
        write_dir_slot(cluster, start_slot + k, &entry)?;
    }
    let mut entry = [0u8; 32];
    entry[0..11].copy_from_slice(short_name);
    entry[11] = attr;
    entry[12] = nt_flags;
    wr16(&mut entry, 20, (first_cluster >> 16) as u16);
    wr16(&mut entry, 26, (first_cluster & 0xFFFF) as u16);
    wr32(&mut entry, 28, size);
    write_dir_slot(cluster, start_slot + lfn_count, &entry)?;
    Ok(())
}

fn update_dir_entry(
    entry_lba: u32,
    entry_off: usize,
    first_cluster: u32,
    size: u32,
) -> Result<(), &'static str> {
    let mut buf = [0u8; SECTOR];
    read_abs(entry_lba, &mut buf)?;
    wr16(&mut buf, entry_off + 20, (first_cluster >> 16) as u16);
    wr16(&mut buf, entry_off + 26, (first_cluster & 0xFFFF) as u16);
    wr32(&mut buf, entry_off + 28, size);
    write_abs(entry_lba, &buf)
}

fn split_parent(path: &str) -> Result<(&str, &str), &'static str> {
    let p = path.trim_matches('/');
    if p.is_empty() {
        return Err("bad path");
    }
    match p.rfind('/') {
        Some(pos) => {
            let parent = &p[..pos];
            let name = &p[pos + 1..];
            if name.is_empty() {
                return Err("bad path");
            }
            Ok((parent, name))
        }
        None => Ok(("", p)),
    }
}

/// Создаёт или перезаписывает файл на FAT32.
pub fn write_file(path: &str, data: &[u8]) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    if path.ends_with('/') {
        return Err("bad path");
    }
    let (parent_path, name) = split_parent(path)?;
    if name == "." || name == ".." {
        return Err("bad file name");
    }
    if name.len() > 255 {
        return Err("name too long");
    }
    let parent = resolve(parent_path)?;
    if !parent.is_dir {
        return Err("not a directory");
    }
    let parent_cluster = parent.first_cluster;
    let existing = find_in_dir(parent_cluster, name)?;
    if let Some(e) = existing {
        if e.is_dir {
            return Err("is a directory");
        }
    }

    // Сначала пишем данные в новые кластеры, чтобы при ошибке не испортить старый файл.
    let mut new_first = 0u32;
    let mut new_prev = 0u32;
    let mut written = 0usize;
    let mut result: Result<(), &'static str> = Ok(());
    while written < data.len() {
        let c = match alloc_cluster() {
            Ok(c) => c,
            Err(e) => {
                result = Err(e);
                break;
            }
        };
        if new_first == 0 {
            new_first = c;
        }
        if new_prev != 0 {
            if let Err(e) = write_fat_entry(new_prev, c) {
                let _ = free_chain(c);
                result = Err(e);
                break;
            }
        }
        new_prev = c;
        let base_lba = match cluster_lba(c) {
            Ok(l) => l,
            Err(e) => {
                let _ = free_chain(c);
                result = Err(e);
                break;
            }
        };
        for sec in 0..f.sectors_per_cluster as u32 {
            let mut sbuf = [0u8; SECTOR];
            if written < data.len() {
                let take = (data.len() - written).min(SECTOR);
                sbuf[..take].copy_from_slice(&data[written..written + take]);
                written += take;
            }
            if let Err(e) = write_abs(base_lba + sec, &sbuf) {
                result = Err(e);
                break;
            }
        }
        if result.is_err() {
            break;
        }
    }
    if let Err(e) = result {
        if new_first != 0 {
            let _ = free_chain(new_first);
        }
        return Err(e);
    }

    let mut short_name = [b' '; 11];
    let mut nt_flags = 0u8;
    let mut lfn_units = [0u16; 260];
    let mut lfn_len = 0usize;
    if existing.is_none() {
        match make_short_name(parent_cluster, name) {
            Ok((s, flags, need_lfn)) => {
                short_name = s;
                nt_flags = flags;
                if need_lfn {
                    lfn_len = utf8_to_utf16(name, &mut lfn_units);
                    if lfn_len == 0 {
                        if new_first != 0 {
                            let _ = free_chain(new_first);
                        }
                        return Err("bad file name");
                    }
                }
            }
            Err(e) => {
                if new_first != 0 {
                    let _ = free_chain(new_first);
                }
                return Err(e);
            }
        }
    }

    let dir_res: Result<(), &'static str> = if let Some(e) = existing {
        let old_first = e.first_cluster;
        let res = update_dir_entry(e.entry_lba, e.entry_off, new_first, data.len() as u32);
        if res.is_ok() && old_first != 0 {
            let _ = free_chain(old_first);
        }
        res
    } else {
        write_new_dir_entry(
            parent_cluster,
            &short_name,
            nt_flags,
            &lfn_units[..lfn_len],
            new_first,
            data.len() as u32,
            ATTR_ARCHIVE,
        )
    };
    if let Err(e) = dir_res {
        if new_first != 0 {
            let _ = free_chain(new_first);
        }
        return Err(e);
    }
    invalidate_free_cache();
    let _ = mark_fsinfo_unknown();
    Ok(())
}

/// Помечает удалённой короткую запись каталога и все её LFN-записи.
fn mark_deleted_entry(
    dir_cluster: u32,
    target_lba: u32,
    target_off: usize,
) -> Result<(), &'static str> {
    let f = fs();
    let mut cluster = dir_cluster;
    let mut guard = 0u32;
    let mut lfn_pos: [(u32, usize); 20] = [(0, 0); 20];
    let mut lfn_count = 0usize;
    loop {
        let base_lba = cluster_lba(cluster)?;
        for sec in 0..f.sectors_per_cluster as u32 {
            let lba = base_lba + sec;
            let mut buf = [0u8; SECTOR];
            read_abs(lba, &mut buf)?;
            for idx in 0..16usize {
                let off = idx * 32;
                let first = buf[off];
                if first == 0x00 {
                    return Ok(());
                }
                if first == 0xE5 {
                    lfn_count = 0;
                    continue;
                }
                let attr = buf[off + 11];
                if attr & 0x3F == ATTR_LFN {
                    if first & 0x40 != 0 {
                        lfn_count = 0;
                    }
                    if lfn_count < 20 {
                        lfn_pos[lfn_count] = (lba, off);
                        lfn_count += 1;
                    }
                    continue;
                }
                if lba == target_lba && off == target_off {
                    for i in 0..lfn_count {
                        let (plba, poff) = lfn_pos[i];
                        if plba == lba {
                            buf[poff] = 0xE5;
                        } else {
                            let mut pbuf = [0u8; SECTOR];
                            read_abs(plba, &mut pbuf)?;
                            pbuf[poff] = 0xE5;
                            write_abs(plba, &pbuf)?;
                        }
                    }
                    buf[off] = 0xE5;
                    write_abs(lba, &buf)?;
                    return Ok(());
                }
                lfn_count = 0;
            }
        }
        match next_cluster(cluster)? {
            Some(c) => cluster = c,
            None => break,
        }
        guard += 1;
        if guard > f.cluster_count {
            return Err("directory chain loop");
        }
    }
    Ok(())
}

/// Удаляет файл (не каталог) на FAT32.
pub fn delete_file(path: &str) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let (parent_path, name) = split_parent(path)?;
    let parent = resolve(parent_path)?;
    if !parent.is_dir {
        return Err("not a directory");
    }
    let e = find_in_dir(parent.first_cluster, name)?.ok_or("no such file")?;
    if e.is_dir {
        return Err("is a directory");
    }
    if e.first_cluster != 0 {
        free_chain(e.first_cluster)?;
    }
    mark_deleted_entry(parent.first_cluster, e.entry_lba, e.entry_off)?;
    invalidate_free_cache();
    let _ = mark_fsinfo_unknown();
    Ok(())
}

fn write_dot_entry(cluster: u32, slot: usize, name: &[u8; 11], first_cluster: u32) -> Result<(), &'static str> {
    let mut entry = [0u8; 32];
    entry[0..11].copy_from_slice(name);
    entry[11] = ATTR_DIRECTORY;
    wr16(&mut entry, 20, (first_cluster >> 16) as u16);
    wr16(&mut entry, 26, (first_cluster & 0xFFFF) as u16);
    wr32(&mut entry, 28, 0);
    write_dir_slot(cluster, slot, &entry)
}

fn init_new_dir_cluster(cluster: u32, parent_cluster: u32) -> Result<(), &'static str> {
    let f = fs();
    let base_lba = cluster_lba(cluster)?;
    let zero = [0u8; SECTOR];
    for sec in 0..f.sectors_per_cluster as u32 {
        write_abs(base_lba + sec, &zero)?;
    }
    let dot = *b".          ";
    let dotdot = *b"..         ";
    let parent = if parent_cluster == f.root_cluster {
        0
    } else {
        parent_cluster
    };
    write_dot_entry(cluster, 0, &dot, cluster)?;
    write_dot_entry(cluster, 1, &dotdot, parent)?;
    Ok(())
}

/// Создаёт каталог на FAT32.
pub fn mkdir(path: &str) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let trimmed = path.trim_end_matches('/');
    let (parent_path, name) = split_parent(trimmed)?;
    if name == "." || name == ".." {
        return Err("bad directory name");
    }
    if name.len() > 255 {
        return Err("name too long");
    }
    let parent = resolve(parent_path)?;
    if !parent.is_dir {
        return Err("not a directory");
    }
    let parent_cluster = parent.first_cluster;
    if find_in_dir(parent_cluster, name)?.is_some() {
        return Err("file exists");
    }
    let (short_name, nt_flags, need_lfn) = make_short_name(parent_cluster, name)?;
    let mut lfn_units = [0u16; 260];
    let mut lfn_len = 0usize;
    if need_lfn {
        lfn_len = utf8_to_utf16(name, &mut lfn_units);
        if lfn_len == 0 {
            return Err("bad directory name");
        }
    }
    let cluster = alloc_cluster()?;
    let res = (|| -> Result<(), &'static str> {
        init_new_dir_cluster(cluster, parent_cluster)?;
        write_new_dir_entry(
            parent_cluster,
            &short_name,
            nt_flags,
            &lfn_units[..lfn_len],
            cluster,
            0,
            ATTR_DIRECTORY,
        )
    })();
    if let Err(e) = res {
        let _ = free_chain(cluster);
        return Err(e);
    }
    invalidate_free_cache();
    let _ = mark_fsinfo_unknown();
    Ok(())
}

/// Удаляет пустой каталог на FAT32.
pub fn rmdir(path: &str) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let trimmed = path.trim_end_matches('/');
    let (parent_path, name) = split_parent(trimmed)?;
    let parent = resolve(parent_path)?;
    if !parent.is_dir {
        return Err("not a directory");
    }
    let e = find_in_dir(parent.first_cluster, name)?.ok_or("no such directory")?;
    if !e.is_dir {
        return Err("not a directory");
    }
    if e.first_cluster == f.root_cluster || e.first_cluster == 0 {
        return Err("cannot remove root");
    }
    let mut count = 0usize;
    scan_dir(e.first_cluster, &mut |_| {
        count += 1;
        false
    })?;
    if count > 0 {
        return Err("directory not empty");
    }
    free_chain(e.first_cluster)?;
    mark_deleted_entry(parent.first_cluster, e.entry_lba, e.entry_off)?;
    invalidate_free_cache();
    let _ = mark_fsinfo_unknown();
    Ok(())
}

fn dir_parent_cluster(dir_cluster: u32) -> Option<u32> {
    let f = fs();
    if dir_cluster == f.root_cluster {
        return None;
    }
    let base = cluster_lba(dir_cluster).ok()?;
    let mut buf = [0u8; SECTOR];
    read_abs(base, &mut buf).ok()?;
    let e = &buf[32..64];
    if e[0] != b'.' || e[1] != b'.' {
        return None;
    }
    let c = ((rd16(e, 20) as u32) << 16) | rd16(e, 26) as u32;
    if c == 0 {
        Some(f.root_cluster)
    } else {
        Some(c)
    }
}

fn update_dotdot(dir_cluster: u32, new_parent_cluster: u32) -> Result<(), &'static str> {
    let f = fs();
    let base = cluster_lba(dir_cluster)?;
    let mut buf = [0u8; SECTOR];
    read_abs(base, &mut buf)?;
    let e = &mut buf[32..64];
    if e[0] != b'.' || e[1] != b'.' {
        return Err("bad directory entry");
    }
    let parent = if new_parent_cluster == f.root_cluster {
        0
    } else {
        new_parent_cluster
    };
    wr16(e, 20, (parent >> 16) as u16);
    wr16(e, 26, (parent & 0xFFFF) as u16);
    write_abs(base, &buf)
}

/// Переименовывает или перемещает файл/каталог внутри FAT32.
pub fn rename(src: &str, dst: &str) -> Result<(), &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let s = src.trim_end_matches('/');
    let (src_parent_path, src_name) = split_parent(s)?;
    let src_parent = resolve(src_parent_path)?;
    if !src_parent.is_dir {
        return Err("not a directory");
    }
    let src_entry = find_in_dir(src_parent.first_cluster, src_name)?.ok_or("no such file")?;

    let dst_trim = dst.trim_end_matches('/');
    let mut dest_parent_cluster;
    let mut dest_name: [u8; 256] = [0; 256];
    let mut dest_name_len;
    if let Ok(dst_node) = resolve(dst_trim) {
        if dst_node.is_dir {
            dest_parent_cluster = dst_node.first_cluster;
            let n = src_name.len().min(255);
            dest_name[..n].copy_from_slice(src_name.as_bytes());
            dest_name_len = n;
        } else {
            let (dp, dn) = split_parent(dst_trim)?;
            let dp_node = resolve(dp)?;
            if !dp_node.is_dir {
                return Err("not a directory");
            }
            dest_parent_cluster = dp_node.first_cluster;
            let n = dn.len().min(255);
            dest_name[..n].copy_from_slice(dn.as_bytes());
            dest_name_len = n;
        }
    } else {
        let (dp, dn) = split_parent(dst_trim)?;
        let dp_node = resolve(dp)?;
        if !dp_node.is_dir {
            return Err("not a directory");
        }
        dest_parent_cluster = dp_node.first_cluster;
        let n = dn.len().min(255);
        dest_name[..n].copy_from_slice(dn.as_bytes());
        dest_name_len = n;
    }
    let dest_name_str = unsafe { core::str::from_utf8_unchecked(&dest_name[..dest_name_len]) };
    if dest_name_str == "." || dest_name_str == ".." || dest_name_str.is_empty() {
        return Err("bad destination name");
    }
    if dest_parent_cluster == src_parent.first_cluster && dest_name_str == src_name {
        return Ok(());
    }
    // Нельзя переместить каталог внутрь самого себя.
    if src_entry.is_dir {
        let mut cur = Some(dest_parent_cluster);
        let mut guard = 0u32;
        while let Some(c) = cur {
            if c == src_entry.first_cluster {
                return Err("cannot move directory into itself");
            }
            if c == f.root_cluster || guard > f.cluster_count {
                break;
            }
            cur = dir_parent_cluster(c);
            guard += 1;
        }
    }
    // Если в пункте назначения уже есть запись — файл можно перезаписать.
    if let Some(existing) = find_in_dir(dest_parent_cluster, dest_name_str)? {
        if existing.is_dir || src_entry.is_dir {
            return Err("file exists");
        }
        if existing.first_cluster != 0 {
            free_chain(existing.first_cluster)?;
        }
        mark_deleted_entry(dest_parent_cluster, existing.entry_lba, existing.entry_off)?;
    }
    let (short_name, nt_flags, need_lfn) = make_short_name(dest_parent_cluster, dest_name_str)?;
    let mut lfn_units = [0u16; 260];
    let mut lfn_len = 0usize;
    if need_lfn {
        lfn_len = utf8_to_utf16(dest_name_str, &mut lfn_units);
        if lfn_len == 0 {
            return Err("bad destination name");
        }
    }
    write_new_dir_entry(
        dest_parent_cluster,
        &short_name,
        nt_flags,
        &lfn_units[..lfn_len],
        src_entry.first_cluster,
        src_entry.size,
        if src_entry.is_dir { ATTR_DIRECTORY } else { ATTR_ARCHIVE },
    )?;
    if src_entry.is_dir && dest_parent_cluster != src_parent.first_cluster {
        let _ = update_dotdot(src_entry.first_cluster, dest_parent_cluster);
    }
    mark_deleted_entry(src_parent.first_cluster, src_entry.entry_lba, src_entry.entry_off)?;
    let _ = mark_fsinfo_unknown();
    let _ = dest_name_len;
    dest_parent_cluster = dest_parent_cluster;
    Ok(())
}

/// Сведения о занятости диска.
pub fn df() -> Result<DfInfo, &'static str> {
    let f = fs();
    if !f.mounted {
        return Err("not mounted");
    }
    let free = free_clusters()?;
    let cluster_bytes = f.cluster_bytes();
    let total_bytes = f.cluster_count as u64 * cluster_bytes as u64;
    let free_bytes = free as u64 * cluster_bytes as u64;
    Ok(DfInfo {
        total_clusters: f.cluster_count,
        free_clusters: free,
        cluster_bytes,
        total_bytes,
        free_bytes,
        used_bytes: total_bytes - free_bytes,
    })
}

fn parse_bpb(sec: &[u8; SECTOR], drive_idx: usize, part_lba: u32) -> Result<Fat32, &'static str> {
    let bytes_per_sector = rd16(sec, 11);
    if bytes_per_sector != 512 {
        return Err("unsupported sector size");
    }
    let spc = sec[13];
    if spc == 0 || (spc & (spc - 1)) != 0 {
        return Err("bad sectors per cluster");
    }
    let reserved = rd16(sec, 14);
    if reserved == 0 {
        return Err("bad reserved sectors");
    }
    let num_fats = sec[16];
    if num_fats == 0 {
        return Err("bad FAT count");
    }
    let root_entries = rd16(sec, 17);
    if root_entries != 0 {
        return Err("not FAT32 (root entries)");
    }
    let total16 = rd16(sec, 19);
    let total32 = rd32(sec, 32);
    let total = if total16 != 0 {
        total16 as u32
    } else {
        total32
    };
    if total == 0 {
        return Err("bad total sectors");
    }
    let fat16 = rd16(sec, 22);
    let fat32 = rd32(sec, 36);
    if fat16 != 0 || fat32 == 0 {
        return Err("not FAT32 (FAT size)");
    }
    let root_cluster = rd32(sec, 44);
    if root_cluster < 2 {
        return Err("bad root cluster");
    }
    let fat_total = (num_fats as u32)
        .checked_mul(fat32)
        .ok_or("FAT size overflow")?;
    let data_start = (reserved as u32)
        .checked_add(fat_total)
        .ok_or("data start overflow")?;
    if data_start >= total {
        return Err("bad data start");
    }
    let cluster_count = (total - data_start) / spc as u32;
    if cluster_count == 0 {
        return Err("no clusters");
    }
    if root_cluster >= cluster_count + 2 {
        return Err("root cluster out of range");
    }
    let fsinfo_sector = rd16(sec, 48);
    let mut label = [0u8; 11];
    label.copy_from_slice(&sec[71..82]);
    let mut label_len = 11usize;
    while label_len > 0 && (label[label_len - 1] == b' ' || label[label_len - 1] == 0) {
        label_len -= 1;
    }
    Ok(Fat32 {
        mounted: true,
        drive: drive_idx,
        part_lba,
        sectors_per_cluster: spc,
        reserved,
        num_fats,
        fat_size: fat32,
        total_sectors: total,
        root_cluster,
        data_start,
        cluster_count,
        fsinfo_sector,
        label,
        label_len,
    })
}

/// Монтирует FAT32 с указанного ATA-диска (сначала BPB в секторе 0, затем MBR-разделы).
pub fn mount_drive(drive_idx: usize) -> Result<(), &'static str> {
    let d = ata::get(drive_idx).ok_or("no such drive")?;
    if d.sectors == 0 {
        return Err("drive has no sectors");
    }
    let mut sec0 = [0u8; SECTOR];
    ata::read_sector(drive_idx, 0, &mut sec0)?;
    if sec0[510] != 0x55 || sec0[511] != 0xAA {
        return Err("no boot signature");
    }
    if let Ok(fs) = parse_bpb(&sec0, drive_idx, 0) {
        set_fs(fs);
        invalidate_fat_cache();
        invalidate_free_cache();
        return Ok(());
    }
    for i in 0..4usize {
        let off = 446 + i * 16;
        let ptype = sec0[off + 4];
        let start = rd32(&sec0, off + 8);
        if ptype == 0 || start == 0 {
            continue;
        }
        let mut psec = [0u8; SECTOR];
        if ata::read_sector(drive_idx, start, &mut psec).is_err() {
            continue;
        }
        if psec[510] != 0x55 || psec[511] != 0xAA {
            continue;
        }
        if let Ok(fs) = parse_bpb(&psec, drive_idx, start) {
            set_fs(fs);
            invalidate_fat_cache();
            invalidate_free_cache();
            return Ok(());
        }
    }
    Err("no FAT32 filesystem found")
}

/// Ищет FAT32 на подключённых дисках и монтирует первый найденный.
pub fn init() {
    let mut mounted = false;
    for idx in 0..4usize {
        if ata::get(idx).is_none() {
            continue;
        }
        match mount_drive(idx) {
            Ok(()) => {
                let f = fs();
                kprintln!(
                    "fat32: mounted on /disk ({}: {} MiB, {} clusters x {} B, label '{}')",
                    ata::drive_name(idx),
                    (f.total_sectors as u64 * 512) / (1024 * 1024),
                    f.cluster_count,
                    f.cluster_bytes(),
                    f.label_str()
                );
                mounted = true;
                break;
            }
            Err(e) => {
                kprintln!("fat32: {}: {}", ata::drive_name(idx), e);
            }
        }
    }
    if !mounted {
        if ata::count() == 0 {
            kprintln!("fat32: no disk attached");
        } else {
            kprintln!("fat32: no FAT32 filesystem found");
        }
    }
}
