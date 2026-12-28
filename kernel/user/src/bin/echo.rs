// echo: читает символы с клавиатуры через syscall read и повторяет их.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    print("echo: type something and press Enter\n");
    let mut buf = [0u8; 64];
    loop {
        let n = read(0, &mut buf);
        if n <= 0 {
            break;
        }
        let n = n as usize;
        write(1, &buf[..n]);
        if buf[..n].contains(&b'\n') {
            break;
        }
    }
    print("echo: done\n");
    exit(0);
}
