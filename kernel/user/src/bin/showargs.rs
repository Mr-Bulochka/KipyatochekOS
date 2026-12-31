// showargs: печатает argv, env и cwd — используется для проверки shebang и PATH.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("showargs: pid=");
    print_i32(getpid());
    print(" ppid=");
    print_i32(getppid());
    print(" argc=");
    print_i32(argc() as i32);
    print("\n");
    for i in 0..argc() {
        if let Some(a) = arg(i) {
            print("showargs: argv[");
            print_i32(i as i32);
            print("]=");
            print(a);
            print("\n");
        }
    }
    if let Some(p) = env("PATH") {
        print("showargs: PATH=");
        print(p);
        print("\n");
    }
    let mut cwd = [0u8; 128];
    let n = getcwd(&mut cwd);
    if n > 0 {
        print("showargs: cwd=");
        write(1, &cwd[..n as usize]);
        print("\n");
    }
    exit(0);
}
