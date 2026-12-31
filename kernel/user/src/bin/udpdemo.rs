// udpdemo: пользовательские UDP-сокеты через loopback: bind/recvfrom/sendto
// на сервере и connect/send/recv + sendto/recvfrom на клиенте.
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

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("udpdemo: pid=");
    print_i32(getpid());
    print(" loopback udp test\n");

    let addr = SockAddrIn::new([127, 0, 0, 1], 7001);
    let lfd = socket(AF_INET as u32, SOCK_DGRAM, 0);
    print("udpdemo: server socket=");
    print_i32(lfd);
    print("\n");
    if lfd < 0 {
        print("udpdemo: socket failed\n");
        exit(1);
    }
    let br = bind(lfd, &addr);
    print("udpdemo: bind=");
    print_i32(br);
    print("\n");
    if br != 0 {
        print("udpdemo: bind FAIL\n");
        exit(2);
    }

    let pid = fork();
    if pid < 0 {
        print("udpdemo: fork failed\n");
        exit(3);
    }
    if pid == 0 {
        close(lfd);
        let cfd = socket(AF_INET as u32, SOCK_DGRAM, 0);
        let cr = connect(cfd, &addr);
        print("udpdemo: child connect=");
        print_i32(cr);
        print(" fd=");
        print_i32(cfd);
        print("\n");
        if cr != 0 {
            exit(10);
        }
        let mut ok = true;
        let s = send(cfd, b"ping-udp");
        print("udpdemo: child send=");
        print_i32(s);
        print("\n");
        let mut buf = [0u8; 128];
        let n = recv(cfd, &mut buf);
        print("udpdemo: child recv=");
        print_i32(n);
        print(" data=");
        if n > 0 {
            write(1, &buf[..n as usize]);
        } else {
            print("<none>");
        }
        print("\n");
        if s != 8 || n != 17 || !eq(&buf[..n as usize], b"UDP-ECHO:ping-udp") {
            ok = false;
        }

        // Второй обмен через sendto/recvfrom.
        let s2 = sendto(cfd, b"ping-udp2", &addr);
        let mut from = SockAddrIn::new([0, 0, 0, 0], 0);
        let n2 = recvfrom(cfd, &mut buf, &mut from);
        print("udpdemo: child sendto=");
        print_i32(s2);
        print(" recvfrom=");
        print_i32(n2);
        print(" from_port=");
        print_i32(from.port() as i32);
        print(" data=");
        if n2 > 0 {
            write(1, &buf[..n2 as usize]);
        } else {
            print("<none>");
        }
        print("\n");
        if s2 != 9
            || n2 != 18
            || from.port() != 7001
            || !eq(&buf[..n2 as usize], b"UDP-ECHO:ping-udp2")
        {
            ok = false;
        }
        close(cfd);
        print("udpdemo: child ok=");
        print_i32(if ok { 1 } else { 0 });
        print("\n");
        exit(if ok { 0 } else { 11 });
    }

    let mut ok = true;
    let mut peer = SockAddrIn::new([0, 0, 0, 0], 0);
    let mut buf = [0u8; 128];
    let mut reply = [0u8; 128];
    for round in 0..2 {
        let n = recvfrom(lfd, &mut buf, &mut peer);
        print("udpdemo: server recvfrom=");
        print_i32(n);
        print(" peer_port=");
        print_i32(peer.port() as i32);
        print(" data=");
        if n > 0 {
            write(1, &buf[..n as usize]);
        } else {
            print("<none>");
        }
        print("\n");
        let expect: &[u8] = if round == 0 { b"ping-udp" } else { b"ping-udp2" };
        if n != expect.len() as i32 || !eq(&buf[..n as usize], expect) {
            ok = false;
        }
        reply[..9].copy_from_slice(b"UDP-ECHO:");
        for i in 0..n as usize {
            reply[9 + i] = buf[i];
        }
        let s = sendto(lfd, &reply[..9 + n as usize], &peer);
        print("udpdemo: server sendto=");
        print_i32(s);
        print("\n");
        if s != 9 + n {
            ok = false;
        }
    }
    close(lfd);
    let mut status = 0i32;
    let waited = waitpid(pid, &mut status, 0);
    print("udpdemo: waitpid=");
    print_i32(waited);
    print(" status=");
    print_hex(status as u32);
    print("\n");
    if waited != pid || !wifexited(status) || wexitstatus(status) != 0 {
        ok = false;
    }
    print("udpdemo: done ok=");
    print_i32(if ok { 1 } else { 0 });
    print("\n");
    if !ok {
        exit(12);
    }
    exit(0);
}
