// Простая in-memory ФС (ramfs): до 8 файлов, данные лежат в куче.

use crate::allocator;

const MAX_FILES: usize = 8;
const MAX_NAME: usize = 32;

#[derive(Clone, Copy)]
pub struct File {
    pub used: bool,
    pub name: [u8; MAX_NAME],
    pub name_len: usize,
    pub data: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl File {
    const fn empty() -> Self {
        Self {
            used: false,
            name: [0; MAX_NAME],
            name_len: 0,
            data: core::ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }

    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }
}

static mut FILES: [File; MAX_FILES] = [File::empty(); MAX_FILES];

pub fn init() {
    let _ = write_file("readme.txt", b"kOS ramfs: files live in the kernel heap.\nUse: ls, cat <file>, write <file> <text>, rm <file>.\n");
    let _ = write_file("hello.txt", b"Hello from kOS ramfs!\n");
}

fn find(name: &str) -> Option<usize> {
    unsafe {
        let files = &*core::ptr::addr_of!(FILES);
        for (i, f) in files.iter().enumerate() {
            if f.used && f.name_str() == name {
                return Some(i);
            }
        }
        None
    }
}

/// Создаёт или перезаписывает файл. Возвращает Err с текстом ошибки.
pub fn write_file(name: &str, content: &[u8]) -> Result<(), &'static str> {
    if name.is_empty() || name.len() >= MAX_NAME {
        return Err("bad file name");
    }
    unsafe {
        let files = &mut *core::ptr::addr_of_mut!(FILES);
        let idx = match find(name) {
            Some(i) => i,
            None => match files.iter().position(|f| !f.used) {
                Some(i) => {
                    let f = &mut files[i];
                    f.used = true;
                    f.name = [0; MAX_NAME];
                    f.name[..name.len()].copy_from_slice(name.as_bytes());
                    f.name_len = name.len();
                    f.data = core::ptr::null_mut();
                    f.len = 0;
                    f.cap = 0;
                    i
                }
                None => return Err("no free file slots"),
            },
        };

        let f = &mut files[idx];
        if content.len() > f.cap {
            let new_cap = content.len().max(64);
            let new_data = allocator::alloc(new_cap);
            if new_data.is_null() {
                if f.len == 0 {
                    f.used = false;
                }
                return Err("out of memory");
            }
            if !f.data.is_null() {
                core::ptr::copy_nonoverlapping(f.data, new_data, f.len);
                allocator::dealloc(f.data);
            }
            f.data = new_data;
            f.cap = new_cap;
        }
        if !content.is_empty() {
            core::ptr::copy_nonoverlapping(content.as_ptr(), f.data, content.len());
        }
        f.len = content.len();
        Ok(())
    }
}

pub fn read_file(name: &str) -> Option<&'static [u8]> {
    let idx = find(name)?;
    unsafe {
        let files = &*core::ptr::addr_of!(FILES);
        let f = &files[idx];
        if f.data.is_null() {
            Some(&[])
        } else {
            Some(core::slice::from_raw_parts(f.data, f.len))
        }
    }
}

pub fn remove(name: &str) -> bool {
    match find(name) {
        Some(i) => unsafe {
            let files = &mut *core::ptr::addr_of_mut!(FILES);
            let f = &mut files[i];
            if !f.data.is_null() {
                allocator::dealloc(f.data);
            }
            *f = File::empty();
            true
        },
        None => false,
    }
}

pub fn list() -> &'static [File] {
    unsafe { &*core::ptr::addr_of!(FILES) }
}

pub fn file_count() -> usize {
    list().iter().filter(|f| f.used).count()
}
