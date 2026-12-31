// groupdemo: родитель и ребёнок в одной группе процессов — Ctrl+C убивает обоих.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    let parent = getpid();
    let pgid = getpgid(0);
    print("groupdemo: parent pid=");
    print_i32(parent);
    print(" pgid=");
    print_i32(pgid);
    print("\n");
    let pid = fork();
    if pid == 0 {
        print("groupdemo: child pid=");
        print_i32(getpid());
        print(" pgid=");
        print_i32(getpgid(0));
        print(" sleeping\n");
        loop {
            sleep_ms(1000);
        }
    }
    print("groupdemo: parent sleeping (Ctrl+C kills the whole group)\n");
    loop {
        sleep_ms(1000);
    }
}
