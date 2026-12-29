// hello: приветствие из ring 3, argv/envp и чтение файла /hello.txt из ramfs.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("hello: Hello from ring 3! pid=");
    print_i32(getpid());
    print(", argc=");
    print_i32(argc() as i32);
    print("\n");
    for i in 0..argc() {
        if let Some(a) = arg(i) {
            print("hello: argv[");
            print_i32(i as i32);
            print("]=");
            print(a);
            print("\n");
        }
    }
    if let Some(user) = env("USER") {
        print("hello: env USER=");
        print(user);
        print("\n");
    }

    let fd = open("/hello.txt");
    if fd >= 0 {
        print("hello: /hello.txt says: ");
        let mut buf = [0u8; 128];
        loop {
            let n = read(fd, &mut buf);
            if n <= 0 {
                break;
            }
            write(1, &buf[..n as usize]);
        }
        close(fd);
    } else {
        print("hello: cannot open /hello.txt\n");
    }

    print("hello: exiting with code 0\n");
    exit(0);
}
