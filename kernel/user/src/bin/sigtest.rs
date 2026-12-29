// sigtest: ловит SIGINT обработчиком, игнорирует SIGTERM и работает ~10 секунд.
// SIGKILL перехватить нельзя — он завершает процесс.
#![no_std]
#![no_main]

use kos_user::*;

extern "C" fn on_sigint(sig: i32) {
    print("sigtest: caught SIGINT (");
    print_i32(sig);
    print("), continuing...\n");
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    let pid = getpid();
    print("sigtest: pid=");
    print_i32(pid);
    print("\n");
    print("sigtest: catching SIGINT, ignoring SIGTERM, running ~10s\n");
    catch(SIGINT, on_sigint);
    signal(SIGTERM, SIG_IGN);

    for i in 0..100 {
        let r = sleep_ms(100);
        if r == EINTR {
            print("sigtest: sleep interrupted by signal\n");
        }
        if i % 10 == 9 {
            print("sigtest: alive (tick ");
            print_i32(i as i32 + 1);
            print(")\n");
        }
    }
    print("sigtest: finished normally\n");
    exit(0);
}
