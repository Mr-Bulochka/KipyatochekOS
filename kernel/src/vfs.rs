// Небольшой слой между командами shell и файловыми системами:
// пути /disk/... уходят в FAT32, остальные — в ramfs.

use crate::allocator;
use crate::fat32;
use crate::ramfs;

pub const DISK_READ_MAX: usize = 1024 * 1024;

static mut DISK_BUF0: [u8; DISK_READ_MAX] = [0; DISK_READ_MAX];
static mut DISK_BUF1: [u8; DISK_READ_MAX] = [0; DISK_READ_MAX];

pub fn is_disk_path(path: &str) -> bool {
    path == "/disk" || path.starts_with("/disk/")
}

/// Путь внутри FAT32: "/disk" -> "", "/disk/docs/a.txt" -> "docs/a.txt".
pub fn disk_rel(path: &str) -> &str {
    if path == "/disk" {
        return "";
    }
    if let Some(rest) = path.strip_prefix("/disk/") {
        return rest.trim_start_matches('/');
    }
    path.trim_start_matches('/')
}

fn disk_buf(slot: usize) -> &'static mut [u8; DISK_READ_MAX] {
    unsafe {
        if slot == 1 {
            &mut *core::ptr::addr_of_mut!(DISK_BUF1)
        } else {
            &mut *core::ptr::addr_of_mut!(DISK_BUF0)
        }
    }
}

fn read_disk_file(path: &str, slot: usize) -> Option<&'static [u8]> {
    if !fat32::is_mounted() {
        return None;
    }
    let buf = disk_buf(slot);
    match fat32::read_file(disk_rel(path), buf) {
        Ok(n) => Some(unsafe { core::slice::from_raw_parts(buf.as_ptr(), n) }),
        Err(_) => None,
    }
}

/// Читает файл из ramfs или FAT32. Для диска используется статический буфер.
pub fn read_file(path: &str) -> Option<&'static [u8]> {
    if is_disk_path(path) {
        read_disk_file(path, 0)
    } else {
        ramfs::read_file(path)
    }
}

/// То же, но с выбором одного из двух буферов (нужно для cmp двух файлов с диска).
pub fn read_file_slot(path: &str, slot: usize) -> Option<&'static [u8]> {
    if is_disk_path(path) {
        read_disk_file(path, slot)
    } else {
        ramfs::read_file(path)
    }
}

pub fn write_file(path: &str, data: &[u8]) -> Result<(), &'static str> {
    if is_disk_path(path) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::write_file(disk_rel(path), data)
    } else {
        ramfs::write_file(path, data)
    }
}

pub fn append_file(path: &str, data: &[u8]) -> Result<(), &'static str> {
    if !is_disk_path(path) {
        return ramfs::append_file(path, data);
    }
    if !fat32::is_mounted() {
        return Err("disk not mounted");
    }
    let rel = disk_rel(path);
    let old_len = match fat32::resolve(rel) {
        Ok(node) => {
            if node.is_dir {
                return Err("is a directory");
            }
            node.size as usize
        }
        Err("no such file or directory") => 0,
        Err(e) => return Err(e),
    };
    let total = old_len
        .checked_add(data.len())
        .ok_or("file too large")?;
    if total == 0 {
        return fat32::write_file(rel, &[]);
    }
    let buf = allocator::alloc(total);
    if buf.is_null() {
        return Err("out of memory");
    }
    unsafe {
        if old_len > 0 {
            let old = match read_disk_file(path, 1) {
                Some(d) => d,
                None => {
                    allocator::dealloc(buf);
                    return Err("file too large");
                }
            };
            if old.len() < old_len {
                allocator::dealloc(buf);
                return Err("read error");
            }
            core::ptr::copy_nonoverlapping(old.as_ptr(), buf, old_len);
        }
        if !data.is_empty() {
            core::ptr::copy_nonoverlapping(data.as_ptr(), buf.add(old_len), data.len());
        }
        let slice = core::slice::from_raw_parts(buf, total);
        let res = fat32::write_file(rel, slice);
        allocator::dealloc(buf);
        res
    }
}

pub fn touch(path: &str) -> Result<(), &'static str> {
    if !is_disk_path(path) {
        return ramfs::touch(path);
    }
    if !fat32::is_mounted() {
        return Err("disk not mounted");
    }
    let rel = disk_rel(path);
    if fat32::resolve(rel).is_ok() {
        return Ok(());
    }
    fat32::write_file(rel, &[])
}

pub fn exists(path: &str) -> bool {
    if is_disk_path(path) {
        fat32::is_mounted() && fat32::resolve(disk_rel(path)).is_ok()
    } else {
        ramfs::resolve(path).is_some()
    }
}

pub fn is_dir(path: &str) -> bool {
    if is_disk_path(path) {
        fat32::is_mounted()
            && fat32::resolve(disk_rel(path))
                .map(|n| n.is_dir)
                .unwrap_or(false)
    } else {
        ramfs::resolve(path)
            .map(|idx| ramfs::is_dir(idx))
            .unwrap_or(false)
    }
}

pub fn is_file(path: &str) -> bool {
    exists(path) && !is_dir(path)
}

pub fn size(path: &str) -> Option<usize> {
    if is_disk_path(path) {
        if !fat32::is_mounted() {
            return None;
        }
        fat32::resolve(disk_rel(path))
            .ok()
            .map(|n| n.size as usize)
    } else {
        let idx = ramfs::resolve(path)?;
        if idx == ramfs::ROOT {
            Some(0)
        } else {
            ramfs::get(idx).map(|e| e.len)
        }
    }
}

pub fn remove_file(path: &str) -> Result<(), &'static str> {
    if is_disk_path(path) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::delete_file(disk_rel(path))
    } else {
        ramfs::remove_path(path, false)
    }
}
