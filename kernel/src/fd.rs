// Файловые дескрипторы пользовательских процессов: консоль, файлы (через
// объекты с подсчётом ссылок), каналы (pipe), dup/dup2, FD_CLOEXEC.

use crate::allocator;
use crate::sched;

pub const MAX_FD: usize = 16;
pub const FD_CLOEXEC: u32 = 1;

pub const F_GETFD: u32 = 1;
pub const F_SETFD: u32 = 2;
pub const F_GETFL: u32 = 3;
pub const F_SETFL: u32 = 4;

pub const O_RDONLY: u32 = 0;
pub const O_WRONLY: u32 = 1;
pub const O_RDWR: u32 = 2;
pub const O_CREAT: u32 = 0x40;
pub const O_TRUNC: u32 = 0x200;
pub const O_APPEND: u32 = 0x400;

const MAX_PIPES: usize = 16;
const PIPE_CAP: usize = 4096;
const MAX_FILE_OBJS: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub enum FdKind {
    None,
    ConsoleIn,
    ConsoleOut,
    ConsoleErr,
    File { file: usize, offset: usize, writable: bool, append: bool },
    PipeRead { pipe: usize },
    PipeWrite { pipe: usize },
    Socket { sock: usize },
}

#[derive(Clone, Copy)]
pub struct FdEntry {
    pub kind: FdKind,
    pub flags: u32,
    pub open_flags: u32,
}

const EMPTY_FD: FdEntry = FdEntry {
    kind: FdKind::None,
    flags: 0,
    open_flags: 0,
};

struct Pipe {
    used: bool,
    buf: [u8; PIPE_CAP],
    head: usize,
    len: usize,
    readers: u32,
    writers: u32,
}

const EMPTY_PIPE: Pipe = Pipe {
    used: false,
    buf: [0; PIPE_CAP],
    head: 0,
    len: 0,
    readers: 0,
    writers: 0,
};

struct FileObj {
    used: bool,
    refs: u32,
    data: *mut u8,
    len: usize,
    cap: usize,
}

const EMPTY_FILE_OBJ: FileObj = FileObj {
    used: false,
    refs: 0,
    data: core::ptr::null_mut(),
    len: 0,
    cap: 0,
};

static mut TABLES: [[FdEntry; MAX_FD]; sched::MAX_TASKS] =
    [[EMPTY_FD; MAX_FD]; sched::MAX_TASKS];
static mut PIPES: [Pipe; MAX_PIPES] = [EMPTY_PIPE; MAX_PIPES];
static mut FILE_OBJS: [FileObj; MAX_FILE_OBJS] = [EMPTY_FILE_OBJ; MAX_FILE_OBJS];

fn table(pid: usize) -> &'static mut [FdEntry; MAX_FD] {
    unsafe { &mut (*core::ptr::addr_of_mut!(TABLES))[pid] }
}

fn pipes() -> &'static mut [Pipe; MAX_PIPES] {
    unsafe { &mut *core::ptr::addr_of_mut!(PIPES) }
}

fn file_objs() -> &'static mut [FileObj; MAX_FILE_OBJS] {
    unsafe { &mut *core::ptr::addr_of_mut!(FILE_OBJS) }
}

fn init_table(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    let t = table(pid);
    for e in t.iter_mut() {
        *e = EMPTY_FD;
    }
    t[0] = FdEntry {
        kind: FdKind::ConsoleIn,
        flags: 0,
        open_flags: O_RDONLY,
    };
    t[1] = FdEntry {
        kind: FdKind::ConsoleOut,
        flags: 0,
        open_flags: O_WRONLY,
    };
    t[2] = FdEntry {
        kind: FdKind::ConsoleErr,
        flags: 0,
        open_flags: O_WRONLY,
    };
}

/// Инициализирует таблицу fd для нового процесса (0=stdin, 1=stdout, 2=stderr).
pub fn init_task(pid: usize) {
    init_table(pid);
}

/// Копирует таблицу fd при fork: каналы и файловые объекты получают +1 ссылку.
pub fn clone_task(dst: usize, src: usize) {
    if dst >= sched::MAX_TASKS || src >= sched::MAX_TASKS {
        return;
    }
    let src_entries = *table(src);
    init_table(dst);
    let dst_t = table(dst);
    for i in 0..MAX_FD {
        dst_t[i] = src_entries[i];
        match dst_t[i].kind {
            FdKind::PipeRead { pipe } => {
                pipes()[pipe].readers += 1;
            }
            FdKind::PipeWrite { pipe } => {
                pipes()[pipe].writers += 1;
            }
            FdKind::File { file, .. } => {
                file_objs()[file].refs += 1;
            }
            FdKind::Socket { sock } => {
                crate::socket::ref_sock(sock);
            }
            _ => {}
        }
    }
}

fn release_entry(e: &FdEntry) {
    match e.kind {
        FdKind::PipeRead { pipe } => {
            let p = &mut pipes()[pipe];
            if p.readers > 0 {
                p.readers -= 1;
            }
            if p.readers == 0 && p.writers == 0 {
                *p = EMPTY_PIPE;
            }
            sched::wake_kind(sched::BlockKind::Pipe);
        }
        FdKind::PipeWrite { pipe } => {
            let p = &mut pipes()[pipe];
            if p.writers > 0 {
                p.writers -= 1;
            }
            if p.readers == 0 && p.writers == 0 {
                *p = EMPTY_PIPE;
            }
            sched::wake_kind(sched::BlockKind::Pipe);
        }
        FdKind::File { file, .. } => {
            unref_file(file);
        }
        FdKind::Socket { sock } => {
            crate::socket::unref(sock);
        }
        _ => {}
    }
}

/// Закрывает все дескрипторы процесса (при exit).
pub fn close_all(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    let t = table(pid);
    for i in 0..MAX_FD {
        let e = t[i];
        if e.kind != FdKind::None {
            release_entry(&e);
        }
        t[i] = EMPTY_FD;
    }
}

/// Закрывает дескрипторы с FD_CLOEXEC (при exec).
pub fn close_cloexec(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    let t = table(pid);
    for i in 0..MAX_FD {
        if t[i].kind != FdKind::None && t[i].flags & FD_CLOEXEC != 0 {
            let e = t[i];
            t[i] = EMPTY_FD;
            release_entry(&e);
        }
    }
}

pub fn get(pid: usize, fd: usize) -> Option<FdEntry> {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return None;
    }
    let e = table(pid)[fd];
    if e.kind == FdKind::None {
        None
    } else {
        Some(e)
    }
}

pub fn set_offset(pid: usize, fd: usize, offset: usize) {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return;
    }
    let e = &mut table(pid)[fd];
    if let FdKind::File {
        offset: ref mut off, ..
    } = e.kind
    {
        *off = offset;
    }
}

pub fn close(pid: usize, fd: usize) -> i32 {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return -1;
    }
    let t = table(pid);
    if t[fd].kind == FdKind::None {
        return -1;
    }
    let e = t[fd];
    t[fd] = EMPTY_FD;
    release_entry(&e);
    0
}

fn find_free(pid: usize, min: usize) -> Option<usize> {
    let t = table(pid);
    for i in min..MAX_FD {
        if t[i].kind == FdKind::None {
            return Some(i);
        }
    }
    None
}

pub fn alloc_fd(pid: usize) -> Option<usize> {
    if pid >= sched::MAX_TASKS {
        return None;
    }
    find_free(pid, 0)
}

/// Заменяет fd на консольный ввод (для dup2(0, ...)).
pub fn set_console_in(pid: usize, fd: usize) -> bool {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return false;
    }
    if get(pid, fd).is_some() {
        close(pid, fd);
    }
    table(pid)[fd] = FdEntry {
        kind: FdKind::ConsoleIn,
        flags: 0,
        open_flags: O_RDONLY,
    };
    true
}

pub fn dup(pid: usize, old: usize, min: usize) -> i32 {
    let e = match get(pid, old) {
        Some(e) => e,
        None => return -1,
    };
    let new_fd = match find_free(pid, min) {
        Some(f) => f,
        None => return -1,
    };
    install_copy(pid, new_fd, &e);
    new_fd as i32
}

pub fn dup2(pid: usize, old: usize, new_fd: usize) -> i32 {
    let e = match get(pid, old) {
        Some(e) => e,
        None => return -1,
    };
    if new_fd >= MAX_FD {
        return -1;
    }
    if old == new_fd {
        return new_fd as i32;
    }
    if get(pid, new_fd).is_some() {
        close(pid, new_fd);
    }
    install_copy(pid, new_fd, &e);
    new_fd as i32
}

fn install_copy(pid: usize, new_fd: usize, e: &FdEntry) {
    let t = table(pid);
    let mut ne = *e;
    ne.flags &= !FD_CLOEXEC;
    match ne.kind {
        FdKind::PipeRead { pipe } => {
            pipes()[pipe].readers += 1;
        }
        FdKind::PipeWrite { pipe } => {
            pipes()[pipe].writers += 1;
        }
        FdKind::File { file, .. } => {
            file_objs()[file].refs += 1;
        }
        FdKind::Socket { sock } => {
            crate::socket::ref_sock(sock);
        }
        _ => {}
    }
    t[new_fd] = ne;
}

pub fn fcntl(pid: usize, fd: usize, cmd: u32, arg: u32) -> i32 {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return -1;
    }
    let t = table(pid);
    if t[fd].kind == FdKind::None {
        return -1;
    }
    match cmd {
        F_GETFD => (t[fd].flags & FD_CLOEXEC) as i32,
        F_SETFD => {
            t[fd].flags = (t[fd].flags & !FD_CLOEXEC) | (arg & FD_CLOEXEC);
            0
        }
        F_GETFL => t[fd].open_flags as i32,
        F_SETFL => {
            t[fd].open_flags = (t[fd].open_flags & 0x3) | (arg & (O_APPEND | 0x800));
            0
        }
        _ => -1,
    }
}

pub fn open_console_in(pid: usize, fd: usize) -> bool {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return false;
    }
    let t = table(pid);
    if get(pid, fd).is_some() {
        close(pid, fd);
    }
    t[fd] = FdEntry {
        kind: FdKind::ConsoleIn,
        flags: 0,
        open_flags: O_RDONLY,
    };
    true
}

/// Создаёт объект открытого файла (копия данных в куче ядра).
pub fn create_file_obj(data: &[u8]) -> Option<usize> {
    let objs = file_objs();
    let idx = objs.iter().position(|o| !o.used)?;
    let cap = data.len().max(1);
    let ptr = allocator::alloc(cap);
    if ptr.is_null() {
        return None;
    }
    if !data.is_empty() {
        unsafe {
            core::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        }
    }
    objs[idx] = FileObj {
        used: true,
        refs: 1,
        data: ptr,
        len: data.len(),
        cap,
    };
    Some(idx)
}

pub fn ref_file(idx: usize) {
    let objs = file_objs();
    if idx < objs.len() && objs[idx].used {
        objs[idx].refs += 1;
    }
}

pub fn unref_file(idx: usize) {
    let objs = file_objs();
    if idx >= objs.len() || !objs[idx].used {
        return;
    }
    if objs[idx].refs > 0 {
        objs[idx].refs -= 1;
    }
    if objs[idx].refs == 0 {
        if !objs[idx].data.is_null() {
            allocator::dealloc(objs[idx].data);
        }
        objs[idx] = EMPTY_FILE_OBJ;
    }
}

pub fn file_data(idx: usize) -> Option<(*const u8, usize)> {
    let objs = file_objs();
    if idx < objs.len() && objs[idx].used {
        Some((objs[idx].data, objs[idx].len))
    } else {
        None
    }
}

pub fn file_append(idx: usize, data: &[u8]) -> bool {
    let objs = file_objs();
    if idx >= objs.len() || !objs[idx].used {
        return false;
    }
    let need = match objs[idx].len.checked_add(data.len()) {
        Some(n) => n,
        None => return false,
    };
    if need > objs[idx].cap {
        let new_cap = ((need + 63) / 64) * 64;
        let new_ptr = allocator::alloc(new_cap);
        if new_ptr.is_null() {
            return false;
        }
        unsafe {
            if objs[idx].len > 0 {
                core::ptr::copy_nonoverlapping(objs[idx].data, new_ptr, objs[idx].len);
            }
            allocator::dealloc(objs[idx].data);
        }
        objs[idx].data = new_ptr;
        objs[idx].cap = new_cap;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(
            data.as_ptr(),
            objs[idx].data.add(objs[idx].len),
            data.len(),
        );
    }
    objs[idx].len = need;
    true
}

pub fn file_write_at(idx: usize, offset: usize, data: &[u8]) -> bool {
    let objs = file_objs();
    if idx >= objs.len() || !objs[idx].used {
        return false;
    }
    let end = match offset.checked_add(data.len()) {
        Some(e) => e,
        None => return false,
    };
    if end > objs[idx].cap {
        let new_cap = ((end + 63) / 64) * 64;
        let new_ptr = allocator::alloc(new_cap);
        if new_ptr.is_null() {
            return false;
        }
        unsafe {
            if objs[idx].len > 0 {
                core::ptr::copy_nonoverlapping(objs[idx].data, new_ptr, objs[idx].len);
            }
            core::ptr::write_bytes(new_ptr.add(objs[idx].len), 0, new_cap - objs[idx].len);
            allocator::dealloc(objs[idx].data);
        }
        objs[idx].data = new_ptr;
        objs[idx].cap = new_cap;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(data.as_ptr(), objs[idx].data.add(offset), data.len());
    }
    if end > objs[idx].len {
        objs[idx].len = end;
    }
    true
}

/// Устанавливает дескриптор на сокет, забирая одну существующую ссылку
/// (refs = 1 у нового сокета или у принятого из очереди accept).
pub fn install_socket(pid: usize, fd: usize, sock: usize) -> bool {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return false;
    }
    if get(pid, fd).is_some() {
        close(pid, fd);
    }
    table(pid)[fd] = FdEntry {
        kind: FdKind::Socket { sock },
        flags: 0,
        open_flags: O_RDWR,
    };
    true
}

/// Устанавливает файловый дескриптор на объект (с увеличением ссылки объекта).
pub fn install_file(pid: usize, fd: usize, file: usize, offset: usize, writable: bool, append: bool, open_flags: u32) -> bool {
    if pid >= sched::MAX_TASKS || fd >= MAX_FD {
        return false;
    }
    if get(pid, fd).is_some() {
        close(pid, fd);
    }
    ref_file(file);
    table(pid)[fd] = FdEntry {
        kind: FdKind::File {
            file,
            offset,
            writable,
            append,
        },
        flags: 0,
        open_flags,
    };
    true
}

/// Создаёт pipe и два fd (чтение и запись). Возвращает (rfd, wfd).
pub fn pipe_create(pid: usize) -> Option<(usize, usize)> {
    if pid >= sched::MAX_TASKS {
        return None;
    }
    let p_idx = pipes().iter().position(|p| !p.used)?;
    let rfd = find_free(pid, 0)?;
    // Временно занимаем rfd, чтобы wfd не совпал с ним.
    table(pid)[rfd] = FdEntry {
        kind: FdKind::PipeRead { pipe: p_idx },
        flags: 0,
        open_flags: O_RDONLY,
    };
    let wfd = match find_free(pid, 0) {
        Some(f) => f,
        None => {
            table(pid)[rfd] = EMPTY_FD;
            return None;
        }
    };
    pipes()[p_idx] = Pipe {
        used: true,
        buf: [0; PIPE_CAP],
        head: 0,
        len: 0,
        readers: 1,
        writers: 1,
    };
    table(pid)[wfd] = FdEntry {
        kind: FdKind::PipeWrite { pipe: p_idx },
        flags: 0,
        open_flags: O_WRONLY,
    };
    Some((rfd, wfd))
}

pub enum PipeReadResult {
    Data(usize),
    Empty(bool), // true = есть писатели, надо ждать; false = EOF
    Invalid,
}

pub fn pipe_read(pipe: usize, dst: &mut [u8]) -> PipeReadResult {
    let p = &mut pipes()[pipe];
    if !p.used {
        return PipeReadResult::Invalid;
    }
    if p.len == 0 {
        return PipeReadResult::Empty(p.writers > 0);
    }
    let n = dst.len().min(p.len);
    for i in 0..n {
        let pos = (p.head + i) % PIPE_CAP;
        dst[i] = p.buf[pos];
    }
    p.head = (p.head + n) % PIPE_CAP;
    p.len -= n;
    sched::wake_kind(sched::BlockKind::Pipe);
    PipeReadResult::Data(n)
}

pub enum PipeWriteResult {
    Written(usize),
    Full,
    Closed,
    Invalid,
}

pub fn pipe_write(pipe: usize, src: &[u8]) -> PipeWriteResult {
    let p = &mut pipes()[pipe];
    if !p.used {
        return PipeWriteResult::Invalid;
    }
    if p.readers == 0 {
        return PipeWriteResult::Closed;
    }
    let space = PIPE_CAP - p.len;
    if space == 0 {
        return PipeWriteResult::Full;
    }
    let n = src.len().min(space);
    for i in 0..n {
        let pos = (p.head + p.len + i) % PIPE_CAP;
        p.buf[pos] = src[i];
    }
    p.len += n;
    sched::wake_kind(sched::BlockKind::Pipe);
    PipeWriteResult::Written(n)
}
