// tcpdemo: пользовательские TCP-сокеты через loopback: bind/listen/accept,
// connect, send/recv, write/read, shutdown (EOF), повторный bind и connect
// на закрытый порт.
#![no_std]
#![no_main]

use kos_user::*;

fn eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0usize;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn starts_with(a: &[u8], prefix: &[u8]) -> bool {
    a.len() >= prefix.len() && eq(&a[..prefix.len()], prefix)
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("tcpdemo: pid=");
    print_i32(getpid());
    print(" loopback tcp test\n");

    let addr = SockAddrIn::new([127, 0, 0, 1], 7000);
    let lfd = socket(AF_INET as u32, SOCK_STREAM, 0);
    print("tcpdemo: listen socket=");
    print_i32(lfd);
    print("\n");
    if lfd < 0 {
        print("tcpdemo: socket failed\n");
        exit(1);
    }
    let br = bind(lfd, &addr);
    let lr = listen(lfd, 4);
    print("tcpdemo: bind=");
    print_i32(br);
    print(" listen=");
    print_i32(lr);
    print("\n");
    if br != 0 || lr != 0 {
        print("tcpdemo: bind/listen FAIL\n");
        exit(2);
    }

    // Повторный bind на тот же порт должен вернуть -1.
    let dupfd = socket(AF_INET as u32, SOCK_STREAM, 0);
    let dup_bind = bind(dupfd, &addr);
    print("tcpdemo: duplicate bind=");
    print_i32(dup_bind);
    print("\n");
    close(dupfd);
    if dup_bind != -1 {
        print("tcpdemo: duplicate bind FAIL\n");
        exit(3);
    }

    let pid = fork();
    if pid < 0 {
        print("tcpdemo: fork failed\n");
        exit(4);
    }
    if pid == 0 {
        close(lfd);
        let cfd = socket(AF_INET as u32, SOCK_STREAM, 0);
        let cr = connect(cfd, &addr);
        print("tcpdemo: child connect=");
        print_i32(cr);
        print(" fd=");
        print_i32(cfd);
        print("\n");
        if cr != 0 {
            exit(10);
        }
        let msg = b"hello-tcp-socket";
        let s = send(cfd, msg);
        print("tcpdemo: child send=");
        print_i32(s);
        print("\n");
        let mut buf = [0u8; 128];
        let n = recv(cfd, &mut buf);
        print("tcpdemo: child recv=");
        print_i32(n);
        print(" data=");
        if n > 0 {
            write(1, &buf[..n as usize]);
        } else {
            print("<none>");
        }
        print("\n");
        let mut ok = n == 21 && starts_with(&buf[..n as usize], b"ECHO:hello-tcp-socket");

        // Проверяем write/read на сокете.
        let w = write(cfd, b"via-write");
        print("tcpdemo: child write=");
        print_i32(w);
        print("\n");
        let mut b2 = [0u8; 64];
        let n2 = read(cfd, &mut b2);
        print("tcpdemo: child read=");
        print_i32(n2);
        print(" data=");
        if n2 > 0 {
            write(1, &b2[..n2 as usize]);
        } else {
            print("<none>");
        }
        print("\n");
        if w != 9 || n2 != 7 || !eq(&b2[..n2 as usize], b"READ-OK") {
            ok = false;
        }

        // После shutdown(SHUT_WR) родителя recv должен вернуть 0 (EOF).
        let mut b3 = [0u8; 16];
        let eof = recv(cfd, &mut b3);
        print("tcpdemo: child eof=");
        print_i32(eof);
        print("\n");
        if eof != 0 {
            ok = false;
        }
        close(cfd);

        // connect на закрытый порт -> -1 (loopback отвечает RST).
        let bad = socket(AF_INET as u32, SOCK_STREAM, 0);
        let badaddr = SockAddrIn::new([127, 0, 0, 1], 7999);
        let rr = connect(bad, &badaddr);
        print("tcpdemo: child refused=");
        print_i32(rr);
        print("\n");
        if rr != -1 {
            ok = false;
        }
        close(bad);
        print("tcpdemo: child ok=");
        print_i32(if ok { 1 } else { 0 });
        print("\n");
        exit(if ok { 0 } else { 11 });
    }

    let mut peer = SockAddrIn::new([0, 0, 0, 0], 0);
    let cfd = accept_addr(lfd, &mut peer);
    print("tcpdemo: parent accept=");
    print_i32(cfd);
    print(" peer_port=");
    print_i32(peer.port() as i32);
    print("\n");
    if cfd < 0 {
        print("tcpdemo: accept FAIL\n");
        exit(5);
    }
    let mut buf = [0u8; 128];
    let n = recv(cfd, &mut buf);
    print("tcpdemo: parent recv=");
    print_i32(n);
    print(" data=");
    if n > 0 {
        write(1, &buf[..n as usize]);
    } else {
        print("<none>");
    }
    print("\n");
    let mut ok = n == 16 && eq(&buf[..n as usize], b"hello-tcp-socket");
    let mut reply = [0u8; 128];
    reply[..5].copy_from_slice(b"ECHO:");
    for i in 0..n as usize {
        reply[5 + i] = buf[i];
    }
    let s = send(cfd, &reply[..5 + n as usize]);
    print("tcpdemo: parent send reply=");
    print_i32(s);
    print("\n");
    if s != 5 + n {
        ok = false;
    }

    let mut b2 = [0u8; 64];
    let n2 = read(cfd, &mut b2);
    print("tcpdemo: parent read=");
    print_i32(n2);
    print(" data=");
    if n2 > 0 {
        write(1, &b2[..n2 as usize]);
    } else {
        print("<none>");
    }
    print("\n");
    if n2 != 9 || !eq(&b2[..n2 as usize], b"via-write") {
        ok = false;
    }
    let w2 = write(cfd, b"READ-OK");
    print("tcpdemo: parent write=");
    print_i32(w2);
    print("\n");
    if w2 != 7 {
        ok = false;
    }
    let sh = shutdown(cfd, SHUT_WR);
    print("tcpdemo: parent shutdown=");
    print_i32(sh);
    print("\n");
    if sh != 0 {
        ok = false;
    }
    close(cfd);
    close(lfd);

    let mut status = 0i32;
    let waited = waitpid(pid, &mut status, 0);
    print("tcpdemo: waitpid=");
    print_i32(waited);
    print(" status=");
    print_hex(status as u32);
    print("\n");
    if waited != pid || !wifexited(status) || wexitstatus(status) != 0 {
        ok = false;
    }
    print("tcpdemo: done ok=");
    print_i32(if ok { 1 } else { 0 });
    print("\n");
    if !ok {
        exit(12);
    }
    exit(0);
}
