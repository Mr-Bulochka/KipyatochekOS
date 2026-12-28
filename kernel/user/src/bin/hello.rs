// hello: приветствие из ring 3 + чтение файла /hello.txt из ramfs.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    print("hello: Hello from ring 3! pid=");
    print_i32(getpid());
    print("\n");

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
