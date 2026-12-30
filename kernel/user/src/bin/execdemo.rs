// execdemo: заменяет свой образ программой /bin/hello с аргументами.
// PID должен сохраниться, а hello — увидеть argv.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    let pid = getpid();
    print("execdemo: pid=");
    print_i32(pid);
    print(", about to exec /bin/hello\n");
    let r = exec("/bin/hello", &["hello", "from-execdemo", "arg2"]);
    print("execdemo: exec failed, ret=");
    print_i32(r);
    print("\n");
    exit(1);
}
