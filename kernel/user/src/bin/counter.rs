// counter: считает от 1 до 10, между шагами спит через syscall sleep.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    print("counter: pid=");
    print_i32(getpid());
    print(", counting 1..10\n");
    for i in 1..=10 {
        print("counter: ");
        print_i32(i);
        print("\n");
        sleep_ms(50);
    }
    print("counter: done\n");
    exit(0);
}
