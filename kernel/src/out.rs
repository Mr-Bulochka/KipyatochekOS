// Вывод команд shell: либо на консоль (VGA + serial), либо в буфер пайпа/редиректа.
// Здесь же хранится текущий stdin для команд, читающих из пайпа или файла.

use crate::console;
use core::fmt::{self, Write};

pub const MAX_SLOTS: usize = 8;
pub const SLOT_CAP: usize = 64 * 1024;
const MAX_CAPTURE_DEPTH: usize = 4;

static mut SLOTS: [[u8; SLOT_CAP]; MAX_SLOTS] = [[0; SLOT_CAP]; MAX_SLOTS];
static mut SLOT_LEN: [usize; MAX_SLOTS] = [0; MAX_SLOTS];
static mut SLOT_OVER: [bool; MAX_SLOTS] = [false; MAX_SLOTS];

#[derive(Clone, Copy)]
struct Frame {
    slot: usize,
}

static mut FRAMES: [Frame; MAX_CAPTURE_DEPTH] = [Frame { slot: 0 }; MAX_CAPTURE_DEPTH];
static mut DEPTH: usize = 0;

pub fn capture_depth() -> usize {
    unsafe { *core::ptr::addr_of!(DEPTH) }
}

pub fn is_capturing() -> bool {
    capture_depth() > 0
}

/// Начинает перехват вывода в буфер `slot`. Возвращает false, если переполнен стек.
pub fn capture_start(slot: usize) -> bool {
    if slot >= MAX_SLOTS {
        return false;
    }
    unsafe {
        let depth = &mut *core::ptr::addr_of_mut!(DEPTH);
        if *depth >= MAX_CAPTURE_DEPTH {
            return false;
        }
        let frames = &mut *core::ptr::addr_of_mut!(FRAMES);
        let lens = &mut *core::ptr::addr_of_mut!(SLOT_LEN);
        let overs = &mut *core::ptr::addr_of_mut!(SLOT_OVER);
        lens[slot] = 0;
        overs[slot] = false;
        frames[*depth] = Frame { slot };
        *depth += 1;
        true
    }
}

/// Завершает перехват. Возвращает (слот, длина, было ли переполнение).
pub fn capture_stop() -> (usize, usize, bool) {
    unsafe {
        let depth = &mut *core::ptr::addr_of_mut!(DEPTH);
        if *depth == 0 {
            return (0, 0, false);
        }
        *depth -= 1;
        let frames = &*core::ptr::addr_of!(FRAMES);
        let slot = frames[*depth].slot;
        let lens = &*core::ptr::addr_of!(SLOT_LEN);
        let overs = &*core::ptr::addr_of!(SLOT_OVER);
        (slot, lens[slot], overs[slot])
    }
}

pub fn captured(slot: usize) -> &'static [u8] {
    if slot >= MAX_SLOTS {
        return &[];
    }
    unsafe {
        let slots = &*core::ptr::addr_of!(SLOTS);
        let len = (*core::ptr::addr_of!(SLOT_LEN))[slot];
        &slots[slot][..len]
    }
}

fn current_slot() -> Option<usize> {
    unsafe {
        let depth = *core::ptr::addr_of!(DEPTH);
        if depth == 0 {
            None
        } else {
            let frames = &*core::ptr::addr_of!(FRAMES);
            Some(frames[depth - 1].slot)
        }
    }
}

fn append_bytes(bytes: &[u8]) {
    if let Some(slot) = current_slot() {
        unsafe {
            let slots = &mut *core::ptr::addr_of_mut!(SLOTS);
            let lens = &mut *core::ptr::addr_of_mut!(SLOT_LEN);
            let overs = &mut *core::ptr::addr_of_mut!(SLOT_OVER);
            let len = lens[slot];
            let avail = SLOT_CAP - len;
            let n = bytes.len().min(avail);
            if n > 0 {
                slots[slot][len..len + n].copy_from_slice(&bytes[..n]);
                lens[slot] = len + n;
            }
            if n < bytes.len() {
                overs[slot] = true;
            }
        }
    } else {
        console::write_bytes(bytes);
    }
}

pub fn write_str(s: &str) {
    append_bytes(s.as_bytes());
}

pub fn write_bytes(bytes: &[u8]) {
    append_bytes(bytes);
}

pub fn write_fmt(args: fmt::Arguments) {
    if is_capturing() {
        struct CapWriter;
        impl fmt::Write for CapWriter {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                append_bytes(s.as_bytes());
                Ok(())
            }
        }
        let _ = CapWriter.write_fmt(args);
    } else {
        console::write_fmt(args);
    }
}

/// Ошибки всегда идут на консоль, минуя пайп и редирект.
pub fn err_str(s: &str) {
    console::write_str(s);
}

pub fn err_fmt(args: fmt::Arguments) {
    console::write_fmt(args);
}

// --- stdin для команд ---

#[derive(Clone, Copy)]
pub struct StdinState {
    ptr: *const u8,
    len: usize,
    active: bool,
}

static mut STDIN_PTR: *const u8 = core::ptr::null();
static mut STDIN_LEN: usize = 0;
static mut STDIN_ACTIVE: bool = false;

pub fn set_stdin(data: &'static [u8]) {
    unsafe {
        STDIN_PTR = data.as_ptr();
        STDIN_LEN = data.len();
        STDIN_ACTIVE = true;
    }
}

pub fn clear_stdin() {
    unsafe {
        STDIN_PTR = core::ptr::null();
        STDIN_LEN = 0;
        STDIN_ACTIVE = false;
    }
}

pub fn stdin() -> Option<&'static [u8]> {
    unsafe {
        if !*core::ptr::addr_of!(STDIN_ACTIVE) {
            return None;
        }
        let ptr = *core::ptr::addr_of!(STDIN_PTR);
        let len = *core::ptr::addr_of!(STDIN_LEN);
        if len == 0 || ptr.is_null() {
            Some(&[])
        } else {
            Some(core::slice::from_raw_parts(ptr, len))
        }
    }
}

pub fn stdin_save() -> StdinState {
    unsafe {
        StdinState {
            ptr: *core::ptr::addr_of!(STDIN_PTR),
            len: *core::ptr::addr_of!(STDIN_LEN),
            active: *core::ptr::addr_of!(STDIN_ACTIVE),
        }
    }
}

pub fn stdin_restore(state: StdinState) {
    unsafe {
        STDIN_PTR = state.ptr;
        STDIN_LEN = state.len;
        STDIN_ACTIVE = state.active;
    }
}
