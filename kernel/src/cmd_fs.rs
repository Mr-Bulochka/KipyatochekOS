// Команды для работы с ramfs: ls, cd, pwd, mkdir, rm, cp, mv, cat, head, tail и т.д.

use crate::ramfs::{self, Entry, MAX_ENTRIES, ROOT};
use crate::textutil::{self, Lines};
use crate::{errln, oprint, oprintln};
use crate::{keyboard, out, sched, state};

fn join_args(args: &[&str]) -> ([u8; 256], usize) {
    let mut buf = [0u8; 256];
    let mut len = 0usize;
    for (i, a) in args.iter().enumerate() {
        if i > 0 && len < buf.len() {
            buf[len] = b' ';
            len += 1;
        }
        let bytes = a.as_bytes();
        let n = bytes.len().min(buf.len() - len);
        buf[len..len + n].copy_from_slice(&bytes[..n]);
        len += n;
    }
    (buf, len)
}

fn print_size(n: usize, human: bool) {
    if !human {
        oprint!("{}", n);
    } else if n < 1024 {
        oprint!("{}B", n);
    } else if n < 1024 * 1024 {
        oprint!("{}.{}K", n / 1024, (n % 1024) * 10 / 1024);
    } else {
        let mb = n / (1024 * 1024);
        let frac = (n % (1024 * 1024)) * 10 / (1024 * 1024);
        oprint!("{}.{}M", mb, frac);
    }
}

fn sorted_children(dir: u16, out_idx: &mut [usize; MAX_ENTRIES]) -> usize {
    let entries = ramfs::entries();
    let mut n = 0usize;
    for (i, e) in entries.iter().enumerate() {
        if e.used && e.parent == dir && n < out_idx.len() {
            out_idx[n] = i;
            n += 1;
        }
    }
    out_idx[..n].sort_unstable_by(|&a, &b| entries[a].name_str().cmp(entries[b].name_str()));
    n
}

fn print_long_entry(e: &Entry, name: &str, is_dir: bool) {
    oprintln!(
        "{} {:>10}  {}{}",
        if is_dir { 'd' } else { '-' },
        if is_dir { 0 } else { e.len },
        name,
        if is_dir { "/" } else { "" }
    );
}

pub fn ls(args: &[&str]) -> i32 {
    let mut long = false;
    let mut all = false;
    let mut paths: [&str; 16] = [""; 16];
    let mut npaths = 0usize;
    for &a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a[1..].bytes() {
                match c {
                    b'l' => long = true,
                    b'a' => all = true,
                    _ => {
                        errln!("ls: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
        } else if npaths < paths.len() {
            paths[npaths] = a;
            npaths += 1;
        }
    }
    if npaths == 0 {
        paths[0] = ".";
        npaths = 1;
    }
    let mut status = 0;
    for pi in 0..npaths {
        let mut abs_buf = [0u8; 160];
        let path = crate::vfs::abs_path(paths[pi], &mut abs_buf);
        if crate::vfs::is_disk_path(path) {
            if npaths > 1 {
                if pi > 0 {
                    oprintln!();
                }
                oprintln!("{}:", path);
            }
            let st = crate::cmd_disk::ls_disk(path, long, all);
            if st != 0 {
                status = st;
            }
            continue;
        }
        let idx = match ramfs::resolve(path) {
            Some(i) => i,
            None => {
                errln!("ls: {}: no such file or directory", path);
                status = 1;
                continue;
            }
        };
        if npaths > 1 {
            if pi > 0 {
                oprintln!();
            }
            oprintln!("{}:", path);
        }
        if idx != ROOT && !ramfs::get(idx).map(|e| e.is_dir).unwrap_or(false) {
            let e = ramfs::get(idx).unwrap();
            if long {
                print_long_entry(e, e.name_str(), false);
            } else {
                oprintln!("{}", e.name_str());
            }
            continue;
        }
        let mut children = [0usize; MAX_ENTRIES];
        let n = sorted_children(idx, &mut children);
        if long {
            if all {
                oprintln!("d {:>10}  .", 0);
                oprintln!("d {:>10}  ..", 0);
            }
            for &ci in &children[..n] {
                let e = &ramfs::entries()[ci];
                print_long_entry(e, e.name_str(), e.is_dir);
            }
        } else {
            let mut first = true;
            if all {
                oprint!(".  ..");
                first = false;
            }
            for &ci in &children[..n] {
                let e = &ramfs::entries()[ci];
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
    }
    status
}

fn update_pwd() {
    let _ = state::set("PWD", crate::vfs::shell_cwd());
}

pub fn cd(args: &[&str]) -> i32 {
    if args.len() > 1 {
        errln!("usage: cd [dir]");
        return 2;
    }
    let target = if args.is_empty() {
        "/"
    } else if args[0] == "-" {
        match state::get("OLDPWD") {
            Some(p) => p,
            None => {
                errln!("cd: OLDPWD not set");
                return 1;
            }
        }
    } else {
        args[0]
    };
    let old = crate::vfs::shell_cwd();
    let mut old_buf = [0u8; 160];
    let old_len = old.len().min(old_buf.len());
    old_buf[..old_len].copy_from_slice(&old.as_bytes()[..old_len]);
    let mut abs_buf = [0u8; 160];
    let abs = crate::vfs::abs_path(target, &mut abs_buf);
    if !crate::vfs::is_dir(abs) {
        errln!("cd: {}: no such directory", target);
        return 1;
    }
    let mut canon = [0u8; 160];
    let n = abs.len();
    canon[..n].copy_from_slice(abs.as_bytes());
    let canon_str = unsafe { core::str::from_utf8_unchecked(&canon[..n]) };
    if !crate::vfs::is_disk_path(canon_str) {
        let _ = ramfs::cd(canon_str);
    }
    crate::vfs::set_shell_cwd(canon_str);
    let old = unsafe { core::str::from_utf8_unchecked(&old_buf[..old_len]) };
    let _ = state::set("OLDPWD", old);
    update_pwd();
    0
}

pub fn pwd(_args: &[&str]) -> i32 {
    oprintln!("{}", crate::vfs::shell_cwd());
    0
}

pub fn mkdir(args: &[&str]) -> i32 {
    let mut parents = false;
    let mut status = 0;
    let mut any = false;
    for &a in args {
        if a == "-p" {
            parents = true;
            continue;
        }
        any = true;
        let mut abs_buf = [0u8; 160];
        let abs = crate::vfs::abs_path(a, &mut abs_buf);
        let res: Result<(), &'static str> = if crate::vfs::is_disk_path(abs) {
            if parents {
                crate::vfs::mkdir_p(abs)
            } else {
                crate::vfs::mkdir(abs)
            }
        } else if parents {
            ramfs::mkdir_p(abs)
        } else {
            ramfs::mkdir(abs)
        };
        if let Err(e) = res {
            errln!("mkdir: {}: {}", a, e);
            status = 1;
        }
    }
    if !any {
        errln!("usage: mkdir [-p] <dir>...");
        return 2;
    }
    status
}

pub fn rmdir(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: rmdir <dir>...");
        return 2;
    }
    let mut status = 0;
    for &a in args {
        let mut abs_buf = [0u8; 160];
        let abs = crate::vfs::abs_path(a, &mut abs_buf);
        let res: Result<(), &'static str> = if crate::vfs::is_disk_path(abs) {
            crate::vfs::rmdir(abs)
        } else {
            ramfs::rmdir(abs)
        };
        if let Err(e) = res {
            errln!("rmdir: {}: {}", a, e);
            status = 1;
        }
    }
    status
}

pub fn rm(args: &[&str]) -> i32 {
    let mut recursive = false;
    let mut force = false;
    let mut any = false;
    let mut status = 0;
    for &a in args {
        if a.starts_with('-') && a.len() > 1 {
            for c in a[1..].bytes() {
                match c {
                    b'r' | b'R' => recursive = true,
                    b'f' => force = true,
                    _ => {
                        errln!("rm: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
            continue;
        }
        any = true;
        let mut abs_buf = [0u8; 160];
        let abs = crate::vfs::abs_path(a, &mut abs_buf);
        if crate::vfs::is_disk_path(abs) {
            if !crate::vfs::exists(abs) {
                if force {
                    continue;
                }
                errln!("rm: {}: no such file", a);
                status = 1;
                continue;
            }
            if crate::vfs::is_dir(abs) {
                if recursive {
                    let _ = crate::vfs::rmdir(abs);
                } else {
                    errln!("rm: {}: is a directory (use rmdir or rm -r)", a);
                    status = 1;
                }
                continue;
            }
            if let Err(e) = crate::vfs::remove_file(abs) {
                errln!("rm: {}: {}", a, e);
                status = 1;
            }
            continue;
        }
        match ramfs::remove_path(abs, recursive) {
            Ok(()) => {}
            Err(e) => {
                if force && e == "no such file" {
                    continue;
                }
                errln!("rm: {}: {}", a, e);
                status = 1;
            }
        }
    }
    if !any {
        errln!("usage: rm [-r] [-f] <path>...");
        return 2;
    }
    status
}

pub fn cp(args: &[&str]) -> i32 {
    let mut recursive = false;
    let mut files: [&str; 16] = [""; 16];
    let mut n = 0usize;
    for &a in args {
        if a == "-r" || a == "-R" {
            recursive = true;
        } else if n < files.len() {
            files[n] = a;
            n += 1;
        }
    }
    if n < 2 {
        errln!("usage: cp [-r] <src>... <dst>");
        return 2;
    }
    let dst = files[n - 1];
    let mut status = 0;
    for &src in &files[..n - 1] {
        let mut s_abs_buf = [0u8; 160];
        let mut d_abs_buf = [0u8; 160];
        let s_abs = crate::vfs::abs_path(src, &mut s_abs_buf);
        let d_abs = crate::vfs::abs_path(dst, &mut d_abs_buf);
        if crate::vfs::is_disk_path(s_abs) || crate::vfs::is_disk_path(d_abs) {
            if crate::vfs::is_dir(src) {
                errln!("cp: {}: is a directory (directory copy to/from disk is not supported)", src);
                status = 1;
                continue;
            }
            let data = match crate::vfs::read_file(src) {
                Some(d) => d,
                None => {
                    errln!("cp: {}: no such file", src);
                    status = 1;
                    continue;
                }
            };
            let mut dst_buf = [0u8; 256];
            let dst_path = if crate::vfs::is_dir(dst) {
                let base = match src.rfind('/') {
                    Some(pos) => &src[pos + 1..],
                    None => src,
                };
                let mut len = 0usize;
                for &b in dst.as_bytes() {
                    if len < dst_buf.len() {
                        dst_buf[len] = b;
                        len += 1;
                    }
                }
                if len > 0 && dst_buf[len - 1] != b'/' {
                    if len < dst_buf.len() {
                        dst_buf[len] = b'/';
                        len += 1;
                    }
                }
                for &b in base.as_bytes() {
                    if len < dst_buf.len() {
                        dst_buf[len] = b;
                        len += 1;
                    }
                }
                unsafe { core::str::from_utf8_unchecked(&dst_buf[..len]) }
            } else {
                dst
            };
            if let Err(e) = crate::vfs::write_file(dst_path, data) {
                errln!("cp: {} -> {}: {}", src, dst_path, e);
                status = 1;
            }
            continue;
        }
        if let Err(e) = ramfs::copy(src, dst, recursive) {
            errln!("cp: {} -> {}: {}", src, dst, e);
            status = 1;
        }
    }
    status
}

pub fn mv(args: &[&str]) -> i32 {
    if args.len() < 2 {
        errln!("usage: mv <src>... <dst>");
        return 2;
    }
    let dst_raw = args[args.len() - 1];
    let mut status = 0;
    for &src in &args[..args.len() - 1] {
        let mut src_buf = [0u8; 160];
        let mut dst_buf = [0u8; 160];
        let s_abs = crate::vfs::abs_path(src, &mut src_buf);
        let d_abs = crate::vfs::abs_path(dst_raw, &mut dst_buf);
        let res: Result<(), &'static str> = crate::vfs::rename(s_abs, d_abs);
        if let Err(e) = res {
            errln!("mv: {} -> {}: {}", src, dst_raw, e);
            status = 1;
        }
    }
    status
}

pub fn touch(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: touch <file>...");
        return 2;
    }
    let mut status = 0;
    for &a in args {
        if let Err(e) = crate::vfs::touch(a) {
            errln!("touch: {}: {}", a, e);
            status = 1;
        }
    }
    status
}

pub fn stat(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: stat <path>...");
        return 2;
    }
    let mut status = 0;
    for &a in args {
        let mut abs_buf = [0u8; 160];
        let abs = crate::vfs::abs_path(a, &mut abs_buf);
        if crate::vfs::is_disk_path(abs) {
            let st = crate::cmd_disk::stat_disk(abs);
            if st != 0 {
                status = st;
            }
            continue;
        }
        let idx = match ramfs::resolve(abs) {
            Some(i) => i,
            None => {
                errln!("stat: {}: no such file or directory", a);
                status = 1;
                continue;
            }
        };
        let mut path_buf = [0u8; 256];
        let path = ramfs::path_of(idx, &mut path_buf);
        oprintln!("  File: {}", path);
        if idx == ROOT {
            oprintln!("  Type: directory");
            oprintln!("  Size: 0 bytes");
            oprintln!("  Inode: -");
            oprintln!("  Parent: -");
            continue;
        }
        let e = ramfs::get(idx).unwrap();
        oprintln!("  Type: {}", if e.is_dir { "directory" } else { "regular file" });
        oprintln!("  Size: {} bytes", e.len);
        oprintln!("  Blocks: {}", (e.len + 511) / 512);
        oprintln!("  Inode: {}", idx);
        let mut parent_buf = [0u8; 256];
        oprintln!("  Parent: {}", ramfs::path_of(e.parent, &mut parent_buf));
    }
    status
}

fn tree_walk(dir: u16, prefix: &str, depth: usize, dirs: &mut usize, files: &mut usize) {
    if depth >= 8 {
        oprintln!("{}...", prefix);
        return;
    }
    let mut children = [0usize; MAX_ENTRIES];
    let n = sorted_children(dir, &mut children);
    for (i, &ci) in children[..n].iter().enumerate() {
        let e = &ramfs::entries()[ci];
        let last = i + 1 == n;
        oprintln!(
            "{}{}{}{}",
            prefix,
            if last { "`-- " } else { "|-- " },
            e.name_str(),
            if e.is_dir { "/" } else { "" }
        );
        if e.is_dir {
            *dirs += 1;
            let mut next = [0u8; 256];
            let mut len = 0usize;
            for b in prefix.bytes() {
                if len < next.len() {
                    next[len] = b;
                    len += 1;
                }
            }
            let add: &[u8] = if last { b"    " } else { b"|   " };
            for &b in add {
                if len < next.len() {
                    next[len] = b;
                    len += 1;
                }
            }
            let next_prefix = unsafe { core::str::from_utf8_unchecked(&next[..len]) };
            tree_walk(ci as u16, next_prefix, depth + 1, dirs, files);
        } else {
            *files += 1;
        }
    }
}

pub fn tree(args: &[&str]) -> i32 {
    let path = if args.is_empty() { "." } else { args[0] };
    let idx = match ramfs::resolve(path) {
        Some(i) => i,
        None => {
            errln!("tree: {}: no such file or directory", path);
            return 1;
        }
    };
    let mut path_buf = [0u8; 256];
    let root_path = ramfs::path_of(idx, &mut path_buf);
    oprintln!("{}", root_path);
    if idx != ROOT && !ramfs::get(idx).map(|e| e.is_dir).unwrap_or(false) {
        oprintln!("0 directories, 1 file");
        return 0;
    }
    let mut dirs = 0usize;
    let mut files = 0usize;
    tree_walk(idx, "", 0, &mut dirs, &mut files);
    oprintln!();
    oprintln!("{} directories, {} files", dirs, files);
    0
}

fn find_walk(idx: u16, pattern: Option<&str>) {
    let mut children = [0usize; MAX_ENTRIES];
    let n = sorted_children(idx, &mut children);
    for &ci in &children[..n] {
        let e = &ramfs::entries()[ci];
        let mut buf = [0u8; 256];
        let p = ramfs::path_of(ci as u16, &mut buf);
        let matched = match pattern {
            Some(pat) => textutil::glob_match(pat.as_bytes(), e.name_str().as_bytes()),
            None => true,
        };
        if matched {
            oprintln!("{}", p);
        }
        if e.is_dir {
            find_walk(ci as u16, pattern);
        }
    }
}

pub fn find(args: &[&str]) -> i32 {
    let mut path = ".";
    let mut pattern: Option<&str> = None;
    let mut have_path = false;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-name" {
            if i + 1 >= args.len() {
                errln!("find: -name needs a pattern");
                return 2;
            }
            pattern = Some(args[i + 1]);
            i += 2;
        } else if !have_path && !args[i].starts_with('-') {
            path = args[i];
            have_path = true;
            i += 1;
        } else if pattern.is_none() && !args[i].starts_with('-') {
            pattern = Some(args[i]);
            i += 1;
        } else {
            errln!("find: bad argument '{}'", args[i]);
            return 2;
        }
    }
    let idx = match ramfs::resolve(path) {
        Some(i) => i,
        None => {
            errln!("find: {}: no such file or directory", path);
            return 1;
        }
    };
    let mut buf = [0u8; 256];
    let root_path = ramfs::path_of(idx, &mut buf);
    let root_match = match pattern {
        Some(pat) => {
            let base = if idx == ROOT {
                "/"
            } else {
                ramfs::get(idx).unwrap().name_str()
            };
            textutil::glob_match(pat.as_bytes(), base.as_bytes())
        }
        None => true,
    };
    if root_match {
        oprintln!("{}", root_path);
    }
    if idx == ROOT || ramfs::get(idx).map(|e| e.is_dir).unwrap_or(false) {
        find_walk(idx, pattern);
    }
    0
}

fn du_walk(idx: u16, human: bool) -> usize {
    let size = if idx == ROOT || ramfs::get(idx).map(|e| e.is_dir).unwrap_or(false) {
        let mut children = [0usize; MAX_ENTRIES];
        let n = sorted_children(idx, &mut children);
        let mut total = 0usize;
        for &ci in &children[..n] {
            total += du_walk(ci as u16, human);
        }
        total
    } else {
        ramfs::get(idx).map(|e| e.len).unwrap_or(0)
    };
    let mut buf = [0u8; 256];
    let p = ramfs::path_of(idx, &mut buf);
    print_size(size, human);
    oprintln!("\t{}", p);
    size
}

pub fn du(args: &[&str]) -> i32 {
    let mut human = false;
    let mut path = ".";
    for &a in args {
        if a == "-h" {
            human = true;
        } else {
            path = a;
        }
    }
    let idx = match ramfs::resolve(path) {
        Some(i) => i,
        None => {
            errln!("du: {}: no such file or directory", path);
            return 1;
        }
    };
    du_walk(idx, human);
    0
}

pub fn df(_args: &[&str]) -> i32 {
    let total = crate::allocator::total_bytes();
    let used = crate::allocator::used_bytes();
    let free = crate::allocator::free_bytes();
    let pct = if total > 0 { used * 100 / total } else { 0 };
    oprintln!("Filesystem      Size    Used   Avail  Use%  Mounted on");
    oprintln!(
        "ramfs       {:>7}K {:>6}K {:>6}K {:>4}%  /",
        total / 1024,
        used / 1024,
        free / 1024,
        pct
    );
    oprintln!(
        "entries: {}/{} (files {}, dirs {}), file data: {} bytes",
        ramfs::entry_count(),
        MAX_ENTRIES,
        ramfs::file_count(),
        ramfs::dir_count(),
        ramfs::data_bytes()
    );
    crate::cmd_disk::df_disk();
    0
}

pub fn cat(args: &[&str]) -> i32 {
    let mut number = false;
    let mut files: [&str; 16] = [""; 16];
    let mut n = 0usize;
    for &a in args {
        if a == "-n" {
            number = true;
        } else if n < files.len() {
            files[n] = a;
            n += 1;
        }
    }
    let mut status = 0;
    if n == 0 {
        match out::stdin() {
            Some(data) => {
                print_cat_data(data, number);
                return 0;
            }
            None => {
                errln!("usage: cat [-n] <file>...");
                return 2;
            }
        }
    }
    for &f in &files[..n] {
        let data = if f == "-" {
            match out::stdin() {
                Some(d) => d,
                None => {
                    errln!("cat: -: no stdin");
                    status = 1;
                    continue;
                }
            }
        } else {
            if crate::vfs::is_disk_path(f) && !crate::fat32::is_mounted() {
                errln!("cat: {}: disk not mounted", f);
                status = 1;
                continue;
            }
            if crate::vfs::is_dir(f) {
                errln!("cat: {}: is a directory", f);
                status = 1;
                continue;
            }
            match crate::vfs::read_file(f) {
                Some(d) => d,
                None => {
                    errln!("cat: {}: no such file", f);
                    status = 1;
                    continue;
                }
            }
        };
        print_cat_data(data, number);
    }
    status
}

fn print_cat_data(data: &[u8], number: bool) {
    if number {
        let mut line_no = 1usize;
        let mut lines = Lines::new(data);
        while let Some(line) = lines.next() {
            oprint!("{:6}\t", line_no);
            out::write_bytes(line);
            out::write_str("\n");
            line_no += 1;
        }
        return;
    }
    match core::str::from_utf8(data) {
        Ok(text) => {
            out::write_str(text);
            if !text.is_empty() && !text.ends_with('\n') {
                out::write_str("\n");
            }
        }
        Err(_) => out::write_bytes(data),
    }
}

fn parse_n_flag(args: &[&str], default: usize) -> Result<(usize, usize), &'static str> {
    if args.is_empty() {
        return Ok((default, 0));
    }
    let a = args[0];
    if a == "-n" {
        if args.len() < 2 {
            return Err("-n needs a number");
        }
        let n = textutil::parse_i64(args[1]).ok_or("bad line count")?;
        if n < 0 {
            return Err("bad line count");
        }
        Ok((n as usize, 2))
    } else if a.starts_with("-n") && a.len() > 2 {
        let n = textutil::parse_i64(&a[2..]).ok_or("bad line count")?;
        if n < 0 {
            return Err("bad line count");
        }
        Ok((n as usize, 1))
    } else if a.starts_with('-') && a.len() > 1 && a[1..].bytes().all(|b| b.is_ascii_digit()) {
        let n = textutil::parse_i64(&a[1..]).ok_or("bad line count")?;
        Ok((n as usize, 1))
    } else {
        Ok((default, 0))
    }
}

pub fn head(args: &[&str]) -> i32 {
    let (count, used) = match parse_n_flag(args, 10) {
        Ok(v) => v,
        Err(e) => {
            errln!("head: {}", e);
            return 2;
        }
    };
    let files = &args[used..];
    let mut status = 0;
    if files.is_empty() {
        match out::stdin() {
            Some(data) => {
                print_head(data, count);
                return 0;
            }
            None => {
                errln!("usage: head [-n N] <file>...");
                return 2;
            }
        }
    }
    for (i, &f) in files.iter().enumerate() {
        let data = if f == "-" {
            match out::stdin() {
                Some(d) => d,
                None => {
                    errln!("head: -: no stdin");
                    status = 1;
                    continue;
                }
            }
        } else {
            match crate::vfs::read_file(f) {
                Some(d) => d,
                None => {
                    errln!("head: {}: no such file", f);
                    status = 1;
                    continue;
                }
            }
        };
        if files.len() > 1 {
            if i > 0 {
                oprintln!();
            }
            oprintln!("==> {} <==", f);
        }
        print_head(data, count);
    }
    status
}

fn print_head(data: &[u8], count: usize) {
    let mut lines = Lines::new(data);
    let mut i = 0usize;
    while i < count {
        match lines.next() {
            Some(line) => {
                out::write_bytes(line);
                out::write_str("\n");
                i += 1;
            }
            None => break,
        }
    }
}

pub fn tail(args: &[&str]) -> i32 {
    let (count, used) = match parse_n_flag(args, 10) {
        Ok(v) => v,
        Err(e) => {
            errln!("tail: {}", e);
            return 2;
        }
    };
    let files = &args[used..];
    let mut status = 0;
    if files.is_empty() {
        match out::stdin() {
            Some(data) => {
                print_tail(data, count);
                return 0;
            }
            None => {
                errln!("usage: tail [-n N] <file>...");
                return 2;
            }
        }
    }
    for (i, &f) in files.iter().enumerate() {
        let data = if f == "-" {
            match out::stdin() {
                Some(d) => d,
                None => {
                    errln!("tail: -: no stdin");
                    status = 1;
                    continue;
                }
            }
        } else {
            match crate::vfs::read_file(f) {
                Some(d) => d,
                None => {
                    errln!("tail: {}: no such file", f);
                    status = 1;
                    continue;
                }
            }
        };
        if files.len() > 1 {
            if i > 0 {
                oprintln!();
            }
            oprintln!("==> {} <==", f);
        }
        print_tail(data, count);
    }
    status
}

fn print_tail(data: &[u8], count: usize) {
    let total = Lines::new(data).count();
    let skip = total.saturating_sub(count);
    let mut lines = Lines::new(data);
    let mut idx = 0usize;
    while let Some(line) = lines.next() {
        if idx >= skip {
            out::write_bytes(line);
            out::write_str("\n");
        }
        idx += 1;
    }
}

pub fn wc(args: &[&str]) -> i32 {
    let mut show_l = false;
    let mut show_w = false;
    let mut show_c = false;
    let mut files: [&str; 16] = [""; 16];
    let mut n = 0usize;
    for &a in args {
        if a.starts_with('-') && a.len() > 1 && a != "-" {
            for c in a[1..].bytes() {
                match c {
                    b'l' => show_l = true,
                    b'w' => show_w = true,
                    b'c' => show_c = true,
                    _ => {
                        errln!("wc: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
        } else if n < files.len() {
            files[n] = a;
            n += 1;
        }
    }
    if !show_l && !show_w && !show_c {
        show_l = true;
        show_w = true;
        show_c = true;
    }
    let mut total_l = 0usize;
    let mut total_w = 0usize;
    let mut total_c = 0usize;
    let mut status = 0;
    if n == 0 {
        match out::stdin() {
            Some(data) => {
                let (l, w, c) = count_wc(data);
                print_wc(l, w, c, show_l, show_w, show_c, None);
                return 0;
            }
            None => {
                errln!("usage: wc [-l] [-w] [-c] <file>...");
                return 2;
            }
        }
    }
    for &f in &files[..n] {
        let data = if f == "-" {
            match out::stdin() {
                Some(d) => d,
                None => {
                    errln!("wc: -: no stdin");
                    status = 1;
                    continue;
                }
            }
        } else {
            match crate::vfs::read_file(f) {
                Some(d) => d,
                None => {
                    errln!("wc: {}: no such file", f);
                    status = 1;
                    continue;
                }
            }
        };
        let (l, w, c) = count_wc(data);
        total_l += l;
        total_w += w;
        total_c += c;
        print_wc(l, w, c, show_l, show_w, show_c, Some(f));
    }
    if n > 1 {
        print_wc(total_l, total_w, total_c, show_l, show_w, show_c, Some("total"));
    }
    status
}

fn count_wc(data: &[u8]) -> (usize, usize, usize) {
    let mut lines = 0usize;
    let mut words = 0usize;
    let mut in_word = false;
    for &b in data {
        if b == b'\n' {
            lines += 1;
        }
        let ws = matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c);
        if ws {
            in_word = false;
        } else if !in_word {
            words += 1;
            in_word = true;
        }
    }
    (lines, words, data.len())
}

fn print_wc(
    l: usize,
    w: usize,
    c: usize,
    show_l: bool,
    show_w: bool,
    show_c: bool,
    name: Option<&str>,
) {
    let mut first = true;
    if show_l {
        oprint!("{:>7}", l);
        first = false;
    }
    if show_w {
        if !first {
            oprint!(" ");
        }
        oprint!("{:>7}", w);
        first = false;
    }
    if show_c {
        if !first {
            oprint!(" ");
        }
        oprint!("{:>7}", c);
    }
    if let Some(n) = name {
        oprint!(" {}", n);
    }
    oprintln!();
}

pub fn more(args: &[&str]) -> i32 {
    let file = args.first().copied();
    let data = match file {
        Some(f) => match crate::vfs::read_file(f) {
            Some(d) => d,
            None => {
                errln!("more: {}: no such file", f);
                return 1;
            }
        },
        None => match out::stdin() {
            Some(d) => d,
            None => {
                errln!("usage: more <file>");
                return 2;
            }
        },
    };
    if out::is_capturing() {
        out::write_bytes(data);
        return 0;
    }
    let mut lines = Lines::new(data);
    let mut pending: Option<&[u8]> = None;
    loop {
        let mut count = 0usize;
        while count < 20 {
            let line = match pending.take() {
                Some(l) => Some(l),
                None => lines.next(),
            };
            match line {
                Some(l) => {
                    out::write_bytes(l);
                    out::write_str("\n");
                    count += 1;
                }
                None => return 0,
            }
        }
        match lines.next() {
            Some(l) => pending = Some(l),
            None => return 0,
        }
        out::write_str("-- more -- (Enter/Space: next, q: quit) ");
        let key = loop {
            if let Some(c) = keyboard::pop_char() {
                break c;
            }
            sched::yield_now();
        };
        out::write_str("\n");
        if key == b'q' || key == b'Q' {
            return 0;
        }
    }
}

pub fn write(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: write <file> <text>");
        return 2;
    }
    let file = args[0];
    let (buf, len) = join_args(&args[1..]);
    let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
    match crate::vfs::write_file(file, text.as_bytes()) {
        Ok(()) => {
            oprintln!("wrote {} bytes to {}", len, file);
            0
        }
        Err(e) => {
            errln!("write: {}: {}", file, e);
            1
        }
    }
}

pub fn append(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: append <file> <text>");
        return 2;
    }
    let file = args[0];
    let (buf, len) = join_args(&args[1..]);
    let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
    match crate::vfs::append_file(file, text.as_bytes()) {
        Ok(()) => {
            oprintln!("appended {} bytes to {}", len, file);
            0
        }
        Err(e) => {
            errln!("append: {}: {}", file, e);
            1
        }
    }
}

pub fn file(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: file <path>...");
        return 2;
    }
    let mut status = 0;
    for &a in args {
        if !crate::vfs::exists(a) {
            oprintln!("{}: cannot open (no such file)", a);
            status = 1;
            continue;
        }
        if crate::vfs::is_dir(a) {
            oprintln!("{}: directory", a);
            continue;
        }
        let data = crate::vfs::read_file(a).unwrap_or(&[]);
        if data.is_empty() {
            oprintln!("{}: empty", a);
            continue;
        }
        let all_ascii = data.iter().all(|&b| b < 0x80);
        let printable = data
            .iter()
            .all(|&b| b == b'\n' || b == b'\r' || b == b'\t' || (0x20..0x7f).contains(&b));
        if printable {
            oprintln!("{}: ASCII text", a);
        } else if !all_ascii && core::str::from_utf8(data).is_ok() {
            oprintln!("{}: UTF-8 text", a);
        } else {
            oprintln!("{}: data", a);
        }
    }
    status
}

pub fn basename(args: &[&str]) -> i32 {
    if args.is_empty() || args.len() > 2 {
        errln!("usage: basename <path> [suffix]");
        return 2;
    }
    let mut p = args[0];
    while p.len() > 1 && p.ends_with('/') {
        p = &p[..p.len() - 1];
    }
    let mut name = if p == "/" {
        "/"
    } else {
        match p.rfind('/') {
            Some(pos) => &p[pos + 1..],
            None => p,
        }
    };
    if args.len() == 2 {
        let suffix = args[1];
        if name.len() > suffix.len() && name.ends_with(suffix) {
            name = &name[..name.len() - suffix.len()];
        }
    }
    oprintln!("{}", name);
    0
}

pub fn dirname(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: dirname <path>");
        return 2;
    }
    let mut p = args[0];
    while p.len() > 1 && p.ends_with('/') {
        p = &p[..p.len() - 1];
    }
    if p == "/" {
        oprintln!("/");
        return 0;
    }
    match p.rfind('/') {
        None => oprintln!("."),
        Some(0) => oprintln!("/"),
        Some(pos) => oprintln!("{}", &p[..pos]),
    }
    0
}

pub fn realpath(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: realpath <path>");
        return 2;
    }
    let mut buf = [0u8; 160];
    let abs = crate::vfs::abs_path(args[0], &mut buf);
    if crate::vfs::exists(abs) {
        oprintln!("{}", abs);
        0
    } else {
        errln!("realpath: {}: no such file or directory", args[0]);
        1
    }
}

pub fn mkfile(args: &[&str]) -> i32 {
    if args.len() != 2 {
        errln!("usage: mkfile <file> <size>");
        return 2;
    }
    let mut s = args[1];
    let mut mult = 1usize;
    if let Some(last) = s.as_bytes().last() {
        match last {
            b'k' | b'K' => {
                mult = 1024;
                s = &s[..s.len() - 1];
            }
            b'm' | b'M' => {
                mult = 1024 * 1024;
                s = &s[..s.len() - 1];
            }
            _ => {}
        }
    }
    let n = match textutil::parse_i64(s) {
        Some(v) if v >= 0 => v as usize,
        _ => {
            errln!("mkfile: bad size '{}'", args[1]);
            return 2;
        }
    };
    let size = match n.checked_mul(mult) {
        Some(v) if v <= 1024 * 1024 => v,
        _ => {
            errln!("mkfile: size too large (max 1M)");
            return 2;
        }
    };
    match ramfs::create_zeros(args[0], size) {
        Ok(()) => {
            oprintln!("created {} ({} bytes)", args[0], size);
            0
        }
        Err(e) => {
            errln!("mkfile: {}: {}", args[0], e);
            1
        }
    }
}

pub fn cmp(args: &[&str]) -> i32 {
    if args.len() != 2 {
        errln!("usage: cmp <file1> <file2>");
        return 2;
    }
    let a = match crate::vfs::read_file_slot(args[0], 0) {
        Some(d) => d,
        None => {
            errln!("cmp: {}: no such file", args[0]);
            return 2;
        }
    };
    let b = match crate::vfs::read_file_slot(args[1], 1) {
        Some(d) => d,
        None => {
            errln!("cmp: {}: no such file", args[1]);
            return 2;
        }
    };
    let n = a.len().min(b.len());
    for i in 0..n {
        if a[i] != b[i] {
            oprintln!(
                "differ: byte {} (0x{:02x} vs 0x{:02x}), sizes {} vs {}",
                i + 1,
                a[i],
                b[i],
                a.len(),
                b.len()
            );
            return 1;
        }
    }
    if a.len() != b.len() {
        oprintln!("differ: sizes {} vs {} (common prefix {} bytes)", a.len(), b.len(), n);
        return 1;
    }
    oprintln!("identical");
    0
}

pub fn pushd(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: pushd <dir>");
        return 2;
    }
    let mut abs_buf = [0u8; 160];
    let abs = crate::vfs::abs_path(args[0], &mut abs_buf);
    if crate::vfs::is_disk_path(abs) {
        errln!("pushd: {}: directory stack supports ramfs only", args[0]);
        return 1;
    }
    let mut canon = [0u8; 160];
    let n = abs.len();
    canon[..n].copy_from_slice(abs.as_bytes());
    let canon_str = unsafe { core::str::from_utf8_unchecked(&canon[..n]) };
    let old = crate::vfs::shell_cwd();
    let mut old_buf = [0u8; 160];
    let old_len = old.len().min(old_buf.len());
    old_buf[..old_len].copy_from_slice(&old.as_bytes()[..old_len]);
    match ramfs::push_dir(canon_str) {
        Ok(()) => {
            crate::vfs::set_shell_cwd(canon_str);
            let old = unsafe { core::str::from_utf8_unchecked(&old_buf[..old_len]) };
            let _ = state::set("OLDPWD", old);
            update_pwd();
            pwd(&[])
        }
        Err(e) => {
            errln!("pushd: {}: {}", args[0], e);
            1
        }
    }
}

pub fn popd(_args: &[&str]) -> i32 {
    let old = crate::vfs::shell_cwd();
    let mut old_buf = [0u8; 160];
    let old_len = old.len().min(old_buf.len());
    old_buf[..old_len].copy_from_slice(&old.as_bytes()[..old_len]);
    match ramfs::pop_dir() {
        Ok(()) => {
            let mut path_buf = [0u8; 256];
            let p = ramfs::cwd_path(&mut path_buf);
            let mut canon = [0u8; 160];
            let n = p.len().min(canon.len());
            canon[..n].copy_from_slice(&p.as_bytes()[..n]);
            let canon_str = unsafe { core::str::from_utf8_unchecked(&canon[..n]) };
            crate::vfs::set_shell_cwd(canon_str);
            let old = unsafe { core::str::from_utf8_unchecked(&old_buf[..old_len]) };
            let _ = state::set("OLDPWD", old);
            update_pwd();
            pwd(&[])
        }
        Err(e) => {
            errln!("popd: {}", e);
            1
        }
    }
}

pub fn dirs(_args: &[&str]) -> i32 {
    oprint!("{}", crate::vfs::shell_cwd());
    let len = ramfs::stack_len();
    for i in (0..len).rev() {
        let mut b = [0u8; 256];
        oprint!(" {}", ramfs::path_of(ramfs::stack_at(i), &mut b));
    }
    oprintln!();
    0
}
