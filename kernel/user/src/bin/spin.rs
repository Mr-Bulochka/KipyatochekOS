// spin: бесконечный цикл в ring 3 без системных вызовов.
// Нужен, чтобы проверить вытеснение пользовательской задачи по таймеру.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    print("spin: pid=");
    print_i32(getpid());
    print(", busy loop in ring 3 (timer preemption keeps shell alive)\n");
    let mut x: u32 = 0;
    loop {
        unsafe {
            core::ptr::write_volatile(&mut x as *mut u32, x.wrapping_add(1));
        }
    }
}
