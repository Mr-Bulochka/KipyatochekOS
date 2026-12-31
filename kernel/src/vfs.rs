// Небольшой слой между командами shell и файловыми системами:
// пути /disk/... уходят в FAT32, остальные — в ramfs.
// Здесь же хранится текущий каталог shell (может быть /disk/...).

use crate::allocator;
use crate::fat32;
use crate::ramfs;

pub const DISK_READ_MAX: usize = 1024 * 1024;
pub const PATH_MAX: usize = 160;

static mut DISK_BUF0: [u8; DISK_READ_MAX] = [0; DISK_READ_MAX];
static mut DISK_BUF1: [u8; DISK_READ_MAX] = [0; DISK_READ_MAX];

static mut SHELL_CWD: [u8; PATH_MAX] = [0; PATH_MAX];
static mut SHELL_CWD_LEN: usize = 0;

fn init_cwd() {
    unsafe {
        let cwd = &mut *core::ptr::addr_of_mut!(SHELL_CWD);
        cwd[0] = b'/';
        SHELL_CWD_LEN = 1;
    }
}

pub fn shell_cwd() -> &'static str {
    unsafe {
        let len = *core::ptr::addr_of!(SHELL_CWD_LEN);
        if len == 0 {
            init_cwd();
            return "/";
        }
        let cwd = &*core::ptr::addr_of!(SHELL_CWD);
        core::str::from_utf8_unchecked(&cwd[..len])
    }
}

pub fn set_shell_cwd(path: &str) {
    if path.is_empty() || path.len() >= PATH_MAX {
        return;
    }
    unsafe {
        let cwd = &mut *core::ptr::addr_of_mut!(SHELL_CWD);
        cwd[..path.len()].copy_from_slice(path.as_bytes());
        SHELL_CWD_LEN = path.len();
    }
}

/// Нормализует путь относительно базового каталога (без обращения к ФС).
pub fn normalize<'a>(base: &str, path: &str, out: &'a mut [u8; PATH_MAX]) -> &'a str {
    let mut comps: [(&str, usize); 40] = [("", 0); 40];
    let mut n = 0usize;
    let start_base = if path.starts_with('/') { "/" } else { base };
    for c in start_base.split('/') {
        if !c.is_empty() && c != "." {
            if n >= comps.len() {
                return "/";
            }
            comps[n] = (c, c.len());
            n += 1;
        }
    }
    for c in path.split('/') {
        if c.is_empty() || c == "." {
            continue;
        }
        if c == ".." {
            if n > 0 {
                n -= 1;
            }
            continue;
        }
        if n >= comps.len() {
            return "/";
        }
        comps[n] = (c, c.len());
        n += 1;
    }
    if n == 0 {
        out[0] = b'/';
        return unsafe { core::str::from_utf8_unchecked(&out[..1]) };
    }
    let mut pos = 0usize;
    for &(comp, clen) in &comps[..n] {
        if pos + 1 + clen > out.len() {
            return "/";
        }
        out[pos] = b'/';
        pos += 1;
        out[pos..pos + clen].copy_from_slice(comp.as_bytes());
        pos += clen;
    }
    unsafe { core::str::from_utf8_unchecked(&out[..pos]) }
}

/// Абсолютный нормализованный путь относительно текущего каталога shell.
pub fn abs_path<'a>(path: &str, out: &'a mut [u8; PATH_MAX]) -> &'a str {
    let base = shell_cwd();
    normalize(base, path, out)
}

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
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        read_disk_file(abs, 0)
    } else {
        ramfs::read_file(abs)
    }
}

/// То же, но с выбором одного из двух буферов (нужно для cmp двух файлов с диска).
pub fn read_file_slot(path: &str, slot: usize) -> Option<&'static [u8]> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        read_disk_file(abs, slot)
    } else {
        ramfs::read_file(abs)
    }
}

pub fn write_file(path: &str, data: &[u8]) -> Result<(), &'static str> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::write_file(disk_rel(abs), data)
    } else {
        ramfs::write_file(abs, data)
    }
}

pub fn append_file(path: &str, data: &[u8]) -> Result<(), &'static str> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if !is_disk_path(abs) {
        return ramfs::append_file(abs, data);
    }
    if !fat32::is_mounted() {
        return Err("disk not mounted");
    }
    let rel = disk_rel(abs);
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
            let old = match read_disk_file(abs, 1) {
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
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if !is_disk_path(abs) {
        return ramfs::touch(abs);
    }
    if !fat32::is_mounted() {
        return Err("disk not mounted");
    }
    let rel = disk_rel(abs);
    if fat32::resolve(rel).is_ok() {
        return Ok(());
    }
    fat32::write_file(rel, &[])
}

pub fn exists(path: &str) -> bool {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if abs == "/disk" {
            return fat32::is_mounted();
        }
        fat32::is_mounted() && fat32::resolve(disk_rel(abs)).is_ok()
    } else {
        ramfs::resolve(abs).is_some()
    }
}

pub fn is_dir(path: &str) -> bool {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if abs == "/disk" {
            return fat32::is_mounted();
        }
        fat32::is_mounted()
            && fat32::resolve(disk_rel(abs))
                .map(|n| n.is_dir)
                .unwrap_or(false)
    } else {
        ramfs::resolve(abs)
            .map(|idx| ramfs::is_dir(idx))
            .unwrap_or(false)
    }
}

pub fn is_file(path: &str) -> bool {
    exists(path) && !is_dir(path)
}

pub fn size(path: &str) -> Option<usize> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if !fat32::is_mounted() {
            return None;
        }
        fat32::resolve(disk_rel(abs))
            .ok()
            .map(|n| n.size as usize)
    } else {
        let idx = ramfs::resolve(abs)?;
        if idx == ramfs::ROOT {
            Some(0)
        } else {
            ramfs::get(idx).map(|e| e.len)
        }
    }
}

pub fn remove_file(path: &str) -> Result<(), &'static str> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::delete_file(disk_rel(abs))
    } else {
        ramfs::remove_path(abs, false)
    }
}

pub fn mkdir(path: &str) -> Result<(), &'static str> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::mkdir(disk_rel(abs))
    } else {
        ramfs::mkdir(abs)
    }
}

pub fn rmdir(path: &str) -> Result<(), &'static str> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if is_disk_path(abs) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::rmdir(disk_rel(abs))
    } else {
        ramfs::rmdir(abs)
    }
}

pub fn rename(src: &str, dst: &str) -> Result<(), &'static str> {
    let mut sbuf = [0u8; PATH_MAX];
    let mut dbuf = [0u8; PATH_MAX];
    let s_abs = abs_path(src, &mut sbuf);
    let d_abs = abs_path(dst, &mut dbuf);
    if is_disk_path(s_abs) && is_disk_path(d_abs) {
        if !fat32::is_mounted() {
            return Err("disk not mounted");
        }
        fat32::rename(disk_rel(s_abs), disk_rel(d_abs))
    } else if !is_disk_path(s_abs) && !is_disk_path(d_abs) {
        ramfs::rename(s_abs, d_abs)
    } else {
        Err("mv between disk and ramfs is not supported")
    }
}

pub fn mkdir_p(path: &str) -> Result<(), &'static str> {
    let mut buf = [0u8; PATH_MAX];
    let abs = abs_path(path, &mut buf);
    if !is_disk_path(abs) {
        return ramfs::mkdir_p(abs);
    }
    if !fat32::is_mounted() {
        return Err("disk not mounted");
    }
    let rel = disk_rel(abs);
    if rel.is_empty() {
        return Ok(());
    }
    let mut cur = [0u8; PATH_MAX];
    let mut pos = 0usize;
    for comp in rel.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp == ".." {
            return Err("bad path");
        }
        if pos + 1 + comp.len() >= cur.len() {
            return Err("path too long");
        }
        if pos > 0 {
            cur[pos] = b'/';
            pos += 1;
        }
        cur[pos..pos + comp.len()].copy_from_slice(comp.as_bytes());
        pos += comp.len();
        let cstr = unsafe { core::str::from_utf8_unchecked(&cur[..pos]) };
        match fat32::resolve(cstr) {
            Ok(n) => {
                if !n.is_dir {
                    return Err("not a directory");
                }
            }
            Err(_) => fat32::mkdir(cstr)?,
        }
    }
    Ok(())
}

pub fn init() {
    init_cwd();
}
