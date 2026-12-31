// pipedemo: pipe + fork + dup2 + exec + FD_CLOEXEC + dup.
#![no_std]
#![no_main]

use kos_user::*;

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    let mut fds = [0i32; 2];
    let r = pipe(&mut fds);
    if r != 0 {
        print("pipedemo: pipe failed\n");
        exit(1);
    }
    let rfd = fds[0];
    let wfd = fds[1];
    print("pipedemo: pipe rfd=");
    print_i32(rfd);
    print(" wfd=");
    print_i32(wfd);
    print("\n");

    fcntl(rfd, F_SETFD, FD_CLOEXEC);
    let fl = fcntl(rfd, F_GETFD, 0);
    print("pipedemo: rfd FD_CLOEXEC=");
    print_i32(fl);
    let d = dup(wfd);
    let dfl = fcntl(d, F_GETFD, 0);
    print(" dup(wfd)=");
    print_i32(d);
    print(" dup FD_CLOEXEC=");
    print_i32(dfl);
    print("\n");
    close(d);

    let pid = fork();
    if pid < 0 {
        print("pipedemo: fork failed\n");
        exit(2);
    }
    if pid == 0 {
        close(rfd);
        dup2(wfd, 1);
        if wfd != 1 {
            close(wfd);
        }
        exec("/bin/showargs", &["showargs", "from-pipe", "child"]);
        print("pipedemo: exec failed\n");
        exit(3);
    }
    close(wfd);
    let mut buf = [0u8; 512];
    let mut total = 0usize;
    loop {
        if total >= buf.len() {
            break;
        }
        let n = read(rfd, &mut buf[total..]);
        if n <= 0 {
            break;
        }
        total += n as usize;
    }
    close(rfd);
    let mut status = 0i32;
    let waited = waitpid(pid, &mut status, 0);
    print("pipedemo: child pid=");
    print_i32(waited);
    print(" exited=");
    print_i32(if wifexited(status) { 1 } else { 0 });
    print(" code=");
    print_i32(wexitstatus(status));
    print("\n");
    print("pipedemo: read ");
    print_i32(total as i32);
    print(" bytes from pipe:\n");
    write(1, &buf[..total]);
    print("pipedemo: done\n");
    exit(0);
}
