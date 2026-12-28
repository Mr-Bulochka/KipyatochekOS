// bad: проверка изоляции ring 3 — пытается прочитать память ядра (0x00100000).
// Ожидаемое поведение: #PF, ядро завершает процесс, само ядро продолжает работу.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    print("bad: trying to read kernel memory at 0x00100000...\n");
    let ptr = 0x0010_0000 as *const u8;
    let value = unsafe { core::ptr::read_volatile(ptr) };
    print("bad: SURVIVED, read value=");
    print_i32(value as i32);
    print(" (isolation is broken!)\n");
    exit(0);
}
