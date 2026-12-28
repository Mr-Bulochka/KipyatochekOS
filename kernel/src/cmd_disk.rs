// Команды для работы с дисками и FAT32: disks, mount, ls/stat/df для /disk.

use crate::ata;
use crate::fat32::{self, DirEntry};
use crate::ramfs;
use crate::textutil;
use crate::{allocator, errln, oprint, oprintln};

const LS_MAX: usize = 128;
static mut LS_BUF: [DirEntry; LS_MAX] = [DirEntry::empty(); LS_MAX];

pub fn disks(_args: &[&str]) -> i32 {
    let count = ata::count();
    if count == 0 {
        oprintln!("no ATA disks found");
        return 0;
    }
    oprintln!("ATA disks (PIO, LBA28):");
    for idx in 0..4usize {
        if let Some(d) = ata::get(idx) {
            oprintln!(
                "  {}: {} ({} sectors, {} MiB, LBA28)",
                ata::drive_name(idx),
                d.model_str(),
                d.sectors,
                d.size_mb()
            );
        }
    }
    if fat32::is_mounted() {
        let f = fat32::fs();
        oprintln!(
            "  FAT32 on /disk: {} (label '{}', {} MiB)",
            ata::drive_name(f.drive),
            f.label_str(),
            f.volume_bytes() / (1024 * 1024)
        );
    } else {
        oprintln!("  FAT32: not mounted (use 'mount /disk')");
    }
    0
}

fn parse_drive(arg: &str) -> Option<usize> {
    if let Some(n) = textutil::parse_i64(arg) {
        if (0..4).contains(&n) {
            return Some(n as usize);
        }
        return None;
    }
    match arg {
        "ide0" | "primary" | "master" => Some(0),
        "ide0-slave" | "slave" => Some(1),
        "ide1" | "secondary" => Some(2),
        "ide1-slave" => Some(3),
        _ => None,
    }
}

pub fn mount(args: &[&str]) -> i32 {
    if args.is_empty() {
        oprintln!(
            "ramfs on / type ramfs (rw, {} entries, {} KiB heap)",
            ramfs::MAX_ENTRIES,
            allocator::total_bytes() / 1024
        );
        if fat32::is_mounted() {
            let f = fat32::fs();
            oprintln!(
                "fat32 on /disk type fat32 (rw, {}, label '{}', {} MiB)",
                ata::drive_name(f.drive),
                f.label_str(),
                f.volume_bytes() / (1024 * 1024)
            );
        } else if ata::count() > 0 {
            oprintln!("fat32: not mounted (use 'mount /disk')");
        } else {
            oprintln!("fat32: no disk attached");
        }
        return 0;
    }

    let drive_idx: Option<usize> = match args.len() {
        1 => {
            if args[0] == "/disk" || args[0] == "disk" {
                ata::first_present()
            } else if let Some(d) = parse_drive(args[0]) {
                Some(d)
            } else {
                errln!("usage: mount [drive] [/disk]");
                return 2;
            }
        }
        2 => {
            if args[1] != "/disk" && args[1] != "disk" {
                errln!("mount: only /disk mount point is supported");
                return 2;
            }
            match parse_drive(args[0]) {
                Some(d) => Some(d),
                None => {
                    errln!("mount: bad drive '{}'", args[0]);
                    return 2;
                }
            }
        }
        _ => {
            errln!("usage: mount [drive] [/disk]");
            return 2;
        }
    };
    let idx = match drive_idx {
        Some(i) => i,
        None => {
            errln!("mount: no disk found");
            return 1;
        }
    };
    match fat32::mount_drive(idx) {
        Ok(()) => {
            let f = fat32::fs();
            oprintln!(
                "mounted fat32 on /disk: {} (label '{}', {} MiB, {} clusters x {} B)",
                ata::drive_name(idx),
                f.label_str(),
                f.volume_bytes() / (1024 * 1024),
                f.cluster_count,
                f.cluster_bytes()
            );
            0
        }
        Err(e) => {
            errln!("mount: {}: {}", ata::drive_name(idx), e);
            1
        }
    }
}

pub fn ls_disk(path: &str, long: bool, all: bool) -> i32 {
    if !fat32::is_mounted() {
        errln!("ls: {}: disk not mounted", path);
        return 1;
    }
    let rel = crate::vfs::disk_rel(path);
    let entries = unsafe { &mut *core::ptr::addr_of_mut!(LS_BUF) };
    let n = match fat32::list_dir(rel, entries) {
        Ok(n) => n,
        Err(e) => {
            errln!("ls: {}: {}", path, e);
            return 1;
        }
    };
    entries[..n].sort_unstable_by(|a, b| a.name_str().cmp(b.name_str()));
    if long {
        if all {
            oprintln!("d {:>10}  .", 0);
            oprintln!("d {:>10}  ..", 0);
        }
        for e in &entries[..n] {
            oprintln!(
                "{} {:>10}  {}{}",
                if e.is_dir { 'd' } else { '-' },
                if e.is_dir { 0 } else { e.size },
                e.name_str(),
                if e.is_dir { "/" } else { "" }
            );
        }
    } else {
        let mut first = true;
        if all {
            oprint!(".  ..");
            first = false;
        }
        for e in &entries[..n] {
            if !first {
                oprint!("  ");
            }
            oprint!("{}{}", e.name_str(), if e.is_dir { "/" } else { "" });
            first = false;
        }
        if !first {
            oprintln!();
        }
    }
    0
}

pub fn stat_disk(path: &str) -> i32 {
    if !fat32::is_mounted() {
        errln!("stat: {}: disk not mounted", path);
        return 1;
    }
    let rel = crate::vfs::disk_rel(path);
    let node = match fat32::resolve(rel) {
        Ok(n) => n,
        Err(e) => {
            errln!("stat: {}: {}", path, e);
            return 1;
        }
    };
    let f = fat32::fs();
    oprintln!("  File: {}", path);
    oprintln!(
        "  Type: {}",
        if node.is_dir {
            "directory"
        } else {
            "regular file"
        }
    );
    oprintln!("  Size: {} bytes", node.size);
    oprintln!("  Blocks: {}", (node.size as usize + 511) / 512);
    oprintln!("  Cluster: {}", node.first_cluster);
    oprintln!(
        "  FAT32: {} (label '{}')",
        ata::drive_name(f.drive),
        f.label_str()
    );
    0
}

pub fn df_disk() {
    if !fat32::is_mounted() {
        if ata::count() > 0 {
            oprintln!("fat32: not mounted (use 'mount /disk')");
        }
        return;
    }
    let f = fat32::fs();
    match fat32::df() {
        Ok(info) => {
            let total_k = info.total_bytes / 1024;
            let used_k = info.used_bytes / 1024;
            let free_k = info.free_bytes / 1024;
            let pct = if info.total_bytes > 0 {
                info.used_bytes * 100 / info.total_bytes
            } else {
                0
            };
            oprintln!(
                "fat32       {:>7}K {:>6}K {:>6}K {:>4}%  /disk",
                total_k, used_k, free_k, pct
            );
            oprintln!(
                "disk: {} clusters ({} free, {} B each), label '{}', {}",
                info.total_clusters,
                info.free_clusters,
                info.cluster_bytes,
                f.label_str(),
                ata::drive_name(f.drive)
            );
        }
        Err(e) => {
            errln!("df: /disk: {}", e);
        }
    }
}
