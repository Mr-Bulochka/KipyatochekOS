// In-memory ФС (ramfs): до 64 файлов и каталогов, имена до 63 символов.
// Данные файлов лежат в куче ядра. Поддерживаются каталоги и пути.

use crate::allocator;

pub const MAX_ENTRIES: usize = 64;
pub const MAX_NAME: usize = 64;
pub const ROOT: u16 = 0xFFFF;
const DIR_STACK_MAX: usize = 8;

#[derive(Clone, Copy)]
pub struct Entry {
    pub used: bool,
    pub is_dir: bool,
    pub name: [u8; MAX_NAME],
    pub name_len: usize,
    pub parent: u16,
    pub data: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl Entry {
    const fn empty() -> Self {
        Self {
            used: false,
            is_dir: false,
            name: [0; MAX_NAME],
            name_len: 0,
            parent: ROOT,
            data: core::ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }

    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }
}

static mut ENTRIES: [Entry; MAX_ENTRIES] = [Entry::empty(); MAX_ENTRIES];
static mut CWD: u16 = ROOT;
static mut DIR_STACK: [u16; DIR_STACK_MAX] = [ROOT; DIR_STACK_MAX];
static mut DIR_STACK_LEN: usize = 0;

fn entry_ptr(idx: usize) -> *mut Entry {
    unsafe { (core::ptr::addr_of_mut!(ENTRIES) as *mut Entry).add(idx) }
}

fn entry_ref(idx: usize) -> &'static Entry {
    unsafe { &*entry_ptr(idx) }
}

fn entry_mut(idx: usize) -> &'static mut Entry {
    unsafe { &mut *entry_ptr(idx) }
}

pub fn entries() -> &'static [Entry] {
    unsafe { &*core::ptr::addr_of!(ENTRIES) }
}

pub fn get(idx: u16) -> Option<&'static Entry> {
    if idx == ROOT || idx as usize >= MAX_ENTRIES {
        None
    } else {
        let e = entry_ref(idx as usize);
        if e.used {
            Some(e)
        } else {
            None
        }
    }
}

pub fn is_dir(idx: u16) -> bool {
    idx == ROOT || get(idx).map(|e| e.is_dir).unwrap_or(false)
}

fn reset_entry(idx: usize) {
    *entry_mut(idx) = Entry::empty();
}

fn free_entry(idx: usize) {
    let e = entry_mut(idx);
    if !e.data.is_null() {
        allocator::dealloc(e.data);
    }
    *e = Entry::empty();
}

fn split_component(mut s: &str) -> Option<(&str, &str)> {
    while let Some(b) = s.as_bytes().first() {
        if *b == b'/' {
            s = &s[1..];
        } else {
            break;
        }
    }
    if s.is_empty() {
        return None;
    }
    match s.find('/') {
        Some(pos) => Some((&s[..pos], &s[pos..])),
        None => Some((s, "")),
    }
}

pub fn find_child(parent: u16, name: &str) -> Option<usize> {
    let entries = entries();
    for (i, e) in entries.iter().enumerate() {
        if e.used && e.parent == parent && e.name_str() == name {
            return Some(i);
        }
    }
    None
}

pub fn resolve(path: &str) -> Option<u16> {
    let mut cur = if path.starts_with('/') {
        ROOT
    } else {
        cwd()
    };
    let mut rest = path;
    while let Some((comp, next)) = split_component(rest) {
        rest = next;
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp == ".." {
            if cur != ROOT {
                cur = entry_ref(cur as usize).parent;
            }
            continue;
        }
        let idx = find_child(cur, comp)?;
        cur = idx as u16;
    }
    Some(cur)
}

/// Разбирает путь на (родительский каталог, имя последнего компонента).
pub fn resolve_parent(path: &str) -> Option<(u16, &str)> {
    let mut cur = if path.starts_with('/') {
        ROOT
    } else {
        cwd()
    };
    let mut rest = path;
    let mut last: Option<&str> = None;
    while let Some((comp, next)) = split_component(rest) {
        rest = next;
        if comp.is_empty() || comp == "." {
            continue;
        }
        if let Some(prev) = last {
            if prev == ".." {
                if cur != ROOT {
                    cur = entry_ref(cur as usize).parent;
                }
            } else {
                let idx = find_child(cur, prev)?;
                if !entry_ref(idx).is_dir {
                    return None;
                }
                cur = idx as u16;
            }
        }
        last = Some(comp);
    }
    let name = last?;
    if name == "." || name == ".." || name.len() >= MAX_NAME {
        return None;
    }
    if cur != ROOT && !entry_ref(cur as usize).is_dir {
        return None;
    }
    Some((cur, name))
}

pub fn cwd() -> u16 {
    unsafe { *core::ptr::addr_of!(CWD) }
}

pub fn cwd_path(buf: &mut [u8]) -> &str {
    path_of(cwd(), buf)
}

pub fn path_of(idx: u16, buf: &mut [u8]) -> &str {
    if idx == ROOT {
        if !buf.is_empty() {
            buf[0] = b'/';
            return unsafe { core::str::from_utf8_unchecked(&buf[..1]) };
        }
        return "";
    }
    let mut pos = buf.len();
    let mut cur = idx;
    loop {
        let e = match get(cur) {
            Some(e) => e,
            None => return "",
        };
        let name = e.name_str().as_bytes();
        if pos < name.len() + 1 {
            return "";
        }
        pos -= name.len();
        buf[pos..pos + name.len()].copy_from_slice(name);
        if e.parent == ROOT {
            if pos == 0 {
                return "";
            }
            pos -= 1;
            buf[pos] = b'/';
            break;
        }
        if pos == 0 {
            return "";
        }
        pos -= 1;
        buf[pos] = b'/';
        cur = e.parent;
    }
    unsafe { core::str::from_utf8_unchecked(&buf[pos..]) }
}

pub fn is_descendant_or_self(parent: u16, ancestor: u16) -> bool {
    if ancestor == ROOT {
        return true;
    }
    let mut cur = parent;
    loop {
        if cur == ancestor {
            return true;
        }
        if cur == ROOT {
            return false;
        }
        cur = entry_ref(cur as usize).parent;
    }
}

fn alloc_entry(parent: u16, name: &str, is_dir: bool) -> Result<usize, &'static str> {
    if name.is_empty() || name.len() >= MAX_NAME || name == "." || name == ".." || name.contains('/') {
        return Err("bad file name");
    }
    if find_child(parent, name).is_some() {
        return Err("file exists");
    }
    let entries = entries();
    let idx = match entries.iter().position(|e| !e.used) {
        Some(i) => i,
        None => return Err("no free file slots"),
    };
    let e = entry_mut(idx);
    *e = Entry::empty();
    e.used = true;
    e.is_dir = is_dir;
    e.name[..name.len()].copy_from_slice(name.as_bytes());
    e.name_len = name.len();
    e.parent = parent;
    Ok(idx)
}

fn ensure_cap(idx: usize, need: usize) -> Result<(), &'static str> {
    let e = entry_mut(idx);
    if need <= e.cap {
        return Ok(());
    }
    let new_cap = ((need + 63) / 64) * 64;
    let new_data = allocator::alloc(new_cap);
    if new_data.is_null() {
        return Err("out of memory");
    }
    if !e.data.is_null() {
        if e.len > 0 {
            unsafe {
                core::ptr::copy_nonoverlapping(e.data, new_data, e.len);
            }
        }
        allocator::dealloc(e.data);
    }
    e.data = new_data;
    e.cap = new_cap;
    Ok(())
}

pub fn write_file(path: &str, content: &[u8]) -> Result<(), &'static str> {
    let (parent, name) = resolve_parent(path).ok_or("bad path or no such directory")?;
    if let Some(idx) = find_child(parent, name) {
        if entry_ref(idx).is_dir {
            return Err("is a directory");
        }
        ensure_cap(idx, content.len())?;
        let e = entry_mut(idx);
        if !content.is_empty() {
            unsafe {
                core::ptr::copy_nonoverlapping(content.as_ptr(), e.data, content.len());
            }
        }
        e.len = content.len();
        Ok(())
    } else {
        let idx = alloc_entry(parent, name, false)?;
        if !content.is_empty() {
            if let Err(err) = ensure_cap(idx, content.len()) {
                reset_entry(idx);
                return Err(err);
            }
            let e = entry_mut(idx);
            unsafe {
                core::ptr::copy_nonoverlapping(content.as_ptr(), e.data, content.len());
            }
            e.len = content.len();
        }
        Ok(())
    }
}

pub fn append_file(path: &str, content: &[u8]) -> Result<(), &'static str> {
    let (parent, name) = resolve_parent(path).ok_or("bad path or no such directory")?;
    if let Some(idx) = find_child(parent, name) {
        if entry_ref(idx).is_dir {
            return Err("is a directory");
        }
        let old_len = entry_ref(idx).len;
        let need = old_len.checked_add(content.len()).ok_or("file too large")?;
        ensure_cap(idx, need)?;
        let e = entry_mut(idx);
        if !content.is_empty() {
            unsafe {
                core::ptr::copy_nonoverlapping(content.as_ptr(), e.data.add(old_len), content.len());
            }
        }
        e.len = need;
        Ok(())
    } else {
        write_file(path, content)
    }
}

pub fn create_zeros(path: &str, size: usize) -> Result<(), &'static str> {
    let (parent, name) = resolve_parent(path).ok_or("bad path or no such directory")?;
    let idx = if let Some(idx) = find_child(parent, name) {
        if entry_ref(idx).is_dir {
            return Err("is a directory");
        }
        idx
    } else {
        alloc_entry(parent, name, false)?
    };
    if size > 0 {
        if let Err(err) = ensure_cap(idx, size) {
            if entry_ref(idx).len == 0 {
                reset_entry(idx);
            }
            return Err(err);
        }
        let e = entry_mut(idx);
        unsafe {
            core::ptr::write_bytes(e.data, 0, size);
        }
    }
    entry_mut(idx).len = size;
    Ok(())
}

pub fn read_file(path: &str) -> Option<&'static [u8]> {
    let idx = resolve(path)?;
    if idx == ROOT {
        return None;
    }
    let e = entry_ref(idx as usize);
    if !e.used || e.is_dir {
        return None;
    }
    if e.data.is_null() || e.len == 0 {
        Some(&[])
    } else {
        Some(unsafe { core::slice::from_raw_parts(e.data, e.len) })
    }
}

pub fn mkdir(path: &str) -> Result<(), &'static str> {
    let (parent, name) = resolve_parent(path).ok_or("bad path or no such directory")?;
    alloc_entry(parent, name, true)?;
    Ok(())
}

pub fn mkdir_p(path: &str) -> Result<(), &'static str> {
    if path.is_empty() {
        return Err("bad path");
    }
    if path == "/" || path == "." {
        return Ok(());
    }
    let mut cur = if path.starts_with('/') { ROOT } else { cwd() };
    let mut rest = path;
    let mut any = false;
    while let Some((comp, next)) = split_component(rest) {
        rest = next;
        if comp.is_empty() || comp == "." {
            continue;
        }
        any = true;
        if comp == ".." {
            if cur != ROOT {
                cur = entry_ref(cur as usize).parent;
            }
            continue;
        }
        match find_child(cur, comp) {
            Some(idx) => {
                if !entry_ref(idx).is_dir {
                    return Err("not a directory");
                }
                cur = idx as u16;
            }
            None => {
                let idx = alloc_entry(cur, comp, true)?;
                cur = idx as u16;
            }
        }
    }
    if !any {
        return Err("bad path");
    }
    Ok(())
}

fn has_children(dir: u16) -> bool {
    entries().iter().any(|e| e.used && e.parent == dir)
}

pub fn rmdir(path: &str) -> Result<(), &'static str> {
    let idx = resolve(path).ok_or("no such directory")?;
    if idx == ROOT {
        return Err("cannot remove /");
    }
    let e = entry_ref(idx as usize);
    if !e.is_dir {
        return Err("not a directory");
    }
    if idx == cwd() {
        return Err("cannot remove current directory");
    }
    if has_children(idx) {
        return Err("directory not empty");
    }
    reset_entry(idx as usize);
    Ok(())
}

fn remove_children(dir: u16) -> Result<(), &'static str> {
    loop {
        let child = entries()
            .iter()
            .enumerate()
            .find(|(_, e)| e.used && e.parent == dir)
            .map(|(i, _)| i);
        let idx = match child {
            Some(i) => i,
            None => break,
        };
        if entry_ref(idx).is_dir {
            remove_children(idx as u16)?;
        }
        free_entry(idx);
    }
    Ok(())
}

pub fn remove_path(path: &str, recursive: bool) -> Result<(), &'static str> {
    let idx = resolve(path).ok_or("no such file")?;
    if idx == ROOT {
        return Err("cannot remove /");
    }
    if idx == cwd() {
        return Err("cannot remove current directory");
    }
    let e = entry_ref(idx as usize);
    if e.is_dir {
        if !recursive {
            return Err("is a directory (use -r)");
        }
        if is_descendant_or_self(cwd(), idx) {
            return Err("directory contains current directory");
        }
        remove_children(idx)?;
    }
    free_entry(idx as usize);
    Ok(())
}

pub fn remove(path: &str) -> bool {
    remove_path(path, false).is_ok()
}

pub fn touch(path: &str) -> Result<(), &'static str> {
    let (parent, name) = resolve_parent(path).ok_or("bad path or no such directory")?;
    if find_child(parent, name).is_some() {
        return Ok(());
    }
    alloc_entry(parent, name, false)?;
    Ok(())
}

pub fn rename(src: &str, dst: &str) -> Result<(), &'static str> {
    let src_idx = resolve(src).ok_or("no such file")?;
    if src_idx == ROOT {
        return Err("cannot move /");
    }
    let src_is_dir = entry_ref(src_idx as usize).is_dir;
    let mut src_name_buf = [0u8; MAX_NAME];
    let src_name_len = entry_ref(src_idx as usize).name_len;
    src_name_buf[..src_name_len].copy_from_slice(&entry_ref(src_idx as usize).name[..src_name_len]);
    let src_name = unsafe { core::str::from_utf8_unchecked(&src_name_buf[..src_name_len]) };

    if let Some(dst_idx) = resolve(dst) {
        if dst_idx == src_idx {
            return Ok(());
        }
        if entry_ref(dst_idx as usize).is_dir {
            if src_is_dir && is_descendant_or_self(dst_idx, src_idx) {
                return Err("cannot move directory into itself");
            }
            match find_child(dst_idx, src_name) {
                Some(existing) if existing == src_idx as usize => return Ok(()),
                Some(_) => return Err("file exists"),
                None => {}
            }
            entry_mut(src_idx as usize).parent = dst_idx;
            return Ok(());
        }
        if src_is_dir {
            return Err("cannot overwrite file with directory");
        }
        let dst_parent = entry_ref(dst_idx as usize).parent;
        let mut dst_name_buf = [0u8; MAX_NAME];
        let dst_name_len = entry_ref(dst_idx as usize).name_len;
        dst_name_buf[..dst_name_len]
            .copy_from_slice(&entry_ref(dst_idx as usize).name[..dst_name_len]);
        free_entry(dst_idx as usize);
        let e = entry_mut(src_idx as usize);
        e.parent = dst_parent;
        e.name = [0; MAX_NAME];
        e.name[..dst_name_len].copy_from_slice(&dst_name_buf[..dst_name_len]);
        e.name_len = dst_name_len;
        return Ok(());
    }

    let (parent, name) = resolve_parent(dst).ok_or("bad destination path")?;
    if src_is_dir && is_descendant_or_self(parent, src_idx) {
        return Err("cannot move directory into itself");
    }
    if find_child(parent, name).is_some() {
        return Err("file exists");
    }
    let e = entry_mut(src_idx as usize);
    e.parent = parent;
    e.name = [0; MAX_NAME];
    e.name[..name.len()].copy_from_slice(name.as_bytes());
    e.name_len = name.len();
    Ok(())
}

fn copy_node(src_idx: usize, dst_parent: u16, dst_name: &str, recursive: bool) -> Result<(), &'static str> {
    let src_is_dir = entry_ref(src_idx).is_dir;
    if src_is_dir {
        if !recursive {
            return Err("is a directory (use -r)");
        }
        let new_dir = alloc_entry(dst_parent, dst_name, true)?;
        let mut children = [0usize; MAX_ENTRIES];
        let mut count = 0usize;
        for (i, e) in entries().iter().enumerate() {
            if e.used && e.parent == src_idx as u16 {
                if count < children.len() {
                    children[count] = i;
                    count += 1;
                }
            }
        }
        for &child in &children[..count] {
            let mut name_buf = [0u8; MAX_NAME];
            let name_len = entry_ref(child).name_len;
            name_buf[..name_len].copy_from_slice(&entry_ref(child).name[..name_len]);
            let name = unsafe { core::str::from_utf8_unchecked(&name_buf[..name_len]) };
            if let Err(err) = copy_node(child, new_dir as u16, name, true) {
                let _ = remove_children(new_dir as u16);
                reset_entry(new_dir);
                return Err(err);
            }
        }
        Ok(())
    } else {
        let src = entry_ref(src_idx);
        let data_ptr = src.data;
        let data_len = src.len;
        let new_idx = alloc_entry(dst_parent, dst_name, false)?;
        if data_len > 0 {
            if let Err(err) = ensure_cap(new_idx, data_len) {
                reset_entry(new_idx);
                return Err(err);
            }
            let e = entry_mut(new_idx);
            unsafe {
                core::ptr::copy_nonoverlapping(data_ptr, e.data, data_len);
            }
            e.len = data_len;
        }
        Ok(())
    }
}

pub fn copy(src: &str, dst: &str, recursive: bool) -> Result<(), &'static str> {
    let src_idx = resolve(src).ok_or("no such file")?;
    if src_idx == ROOT {
        return Err("cannot copy /");
    }
    let src_is_dir = entry_ref(src_idx as usize).is_dir;
    let mut src_name_buf = [0u8; MAX_NAME];
    let src_name_len = entry_ref(src_idx as usize).name_len;
    src_name_buf[..src_name_len].copy_from_slice(&entry_ref(src_idx as usize).name[..src_name_len]);
    let src_name = unsafe { core::str::from_utf8_unchecked(&src_name_buf[..src_name_len]) };

    let dst_parent: u16;
    let mut dst_name_buf = [0u8; MAX_NAME];
    let dst_name_len: usize;

    if let Some(dst_idx) = resolve(dst) {
        if dst_idx == src_idx {
            return Err("same file");
        }
        if entry_ref(dst_idx as usize).is_dir {
            if src_is_dir && is_descendant_or_self(dst_idx, src_idx) {
                return Err("cannot copy directory into itself");
            }
            dst_parent = dst_idx;
            dst_name_buf[..src_name_len].copy_from_slice(&src_name_buf[..src_name_len]);
            dst_name_len = src_name_len;
            if find_child(dst_parent, src_name).is_some() {
                return Err("file exists");
            }
        } else {
            if src_is_dir {
                return Err("cannot overwrite file with directory");
            }
            dst_parent = entry_ref(dst_idx as usize).parent;
            dst_name_len = entry_ref(dst_idx as usize).name_len;
            dst_name_buf[..dst_name_len]
                .copy_from_slice(&entry_ref(dst_idx as usize).name[..dst_name_len]);
            free_entry(dst_idx as usize);
        }
    } else {
        let (parent, name) = resolve_parent(dst).ok_or("bad destination path")?;
        if src_is_dir && is_descendant_or_self(parent, src_idx) {
            return Err("cannot copy directory into itself");
        }
        if find_child(parent, name).is_some() {
            return Err("file exists");
        }
        dst_parent = parent;
        dst_name_len = name.len();
        dst_name_buf[..dst_name_len].copy_from_slice(name.as_bytes());
    }
    let dst_name = unsafe { core::str::from_utf8_unchecked(&dst_name_buf[..dst_name_len]) };
    copy_node(src_idx as usize, dst_parent, dst_name, recursive)
}

pub fn cd(path: &str) -> Result<(), &'static str> {
    let idx = resolve(path).ok_or("no such directory")?;
    if idx != ROOT && !entry_ref(idx as usize).is_dir {
        return Err("not a directory");
    }
    unsafe {
        CWD = idx;
    }
    Ok(())
}

pub fn push_dir(path: &str) -> Result<(), &'static str> {
    let idx = resolve(path).ok_or("no such directory")?;
    if idx != ROOT && !entry_ref(idx as usize).is_dir {
        return Err("not a directory");
    }
    unsafe {
        let len = &mut *core::ptr::addr_of_mut!(DIR_STACK_LEN);
        if *len >= DIR_STACK_MAX {
            return Err("directory stack full");
        }
        let stack = &mut *core::ptr::addr_of_mut!(DIR_STACK);
        stack[*len] = cwd();
        *len += 1;
        CWD = idx;
    }
    Ok(())
}

pub fn pop_dir() -> Result<(), &'static str> {
    unsafe {
        let len = &mut *core::ptr::addr_of_mut!(DIR_STACK_LEN);
        if *len == 0 {
            return Err("directory stack empty");
        }
        *len -= 1;
        let stack = &*core::ptr::addr_of!(DIR_STACK);
        CWD = stack[*len];
    }
    Ok(())
}

pub fn stack_len() -> usize {
    unsafe { *core::ptr::addr_of!(DIR_STACK_LEN) }
}

pub fn stack_at(i: usize) -> u16 {
    unsafe {
        let stack = &*core::ptr::addr_of!(DIR_STACK);
        if i < DIR_STACK_MAX {
            stack[i]
        } else {
            ROOT
        }
    }
}

pub fn file_count() -> usize {
    entries().iter().filter(|e| e.used && !e.is_dir).count()
}

pub fn dir_count() -> usize {
    entries().iter().filter(|e| e.used && e.is_dir).count()
}

pub fn entry_count() -> usize {
    entries().iter().filter(|e| e.used).count()
}

pub fn data_bytes() -> usize {
    entries()
        .iter()
        .filter(|e| e.used && !e.is_dir)
        .map(|e| e.len)
        .sum()
}

pub fn list() -> &'static [Entry] {
    entries()
}

pub fn init() {
    unsafe {
        let entries = &mut *core::ptr::addr_of_mut!(ENTRIES);
        for e in entries.iter_mut() {
            *e = Entry::empty();
        }
        CWD = ROOT;
        DIR_STACK_LEN = 0;
    }
    let _ = mkdir("etc");
    let _ = mkdir("home");
    let _ = mkdir("tmp");
    let _ = write_file(
        "readme.txt",
        b"kOS ramfs: files and directories live in the kernel heap.\nUse: ls, cd, cat, write, echo text > file, help.\n",
    );
    let _ = write_file("hello.txt", b"Hello from kOS ramfs!\n");
    let _ = write_file(
        "etc/motd",
        b"Welcome to kOS kernel milestone 3!\nType 'help' for the command list.\n",
    );
}
