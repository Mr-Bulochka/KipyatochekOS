// forkdemo: родитель делает fork, ребёнок печатает и выходит с кодом 42,
// родитель ждёт его через waitpid и печатает код возврата.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    let parent = getpid();
    print("forkdemo: parent pid=");
    print_i32(parent);
    print(", opening /hello.txt before fork\n");
    let fd = open("/hello.txt");
    if fd < 0 {
        print("forkdemo: cannot open /hello.txt\n");
        exit(1);
    }

    print("forkdemo: forking...\n");
    let pid = fork();
    if pid < 0 {
        print("forkdemo: fork failed\n");
        exit(1);
    }
    if pid == 0 {
        let child = getpid();
        print("forkdemo: child pid=");
        print_i32(child);
        print(", fork returned 0, reading inherited fd\n");
        let mut buf = [0u8; 64];
        let n = read(fd, &mut buf);
        if n > 0 {
            print("forkdemo: child inherited fd says: ");
            write(1, &buf[..n as usize]);
        }
        close(fd);
        print("forkdemo: child exiting with code 42\n");
        exit(42);
    }

    print("forkdemo: parent got child pid=");
    print_i32(pid);
    print("\n");
    let mut status: i32 = -1;
    let waited = waitpid(pid, &mut status, 0);
    if waited < 0 {
        print("forkdemo: waitpid failed\n");
        exit(2);
    }
    print("forkdemo: waitpid returned ");
    print_i32(waited);
    print(", POSIX status=");
    print_hex(status as u32);
    print(", child exit code=");
    print_i32(if wifexited(status) { wexitstatus(status) } else { -1 });
    print("\n");
    // У родителя свой дескриптор с offset = 0: читаем файл заново.
    let mut buf = [0u8; 64];
    let n = read(fd, &mut buf);
    if n > 0 {
        print("forkdemo: parent fd still says: ");
        write(1, &buf[..n as usize]);
    }
    close(fd);
    print("forkdemo: parent done\n");
    exit(0);
}
