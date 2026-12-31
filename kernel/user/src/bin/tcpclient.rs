// tcpclient: пользовательский TCP-клиент через e1000/loopback.
// Использование: run tcpclient <ip> <port> [text]
#![no_std]
#![no_main]

use kos_user::*;

fn parse_ip(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut idx = 0usize;
    let mut val: u32 = 0;
    let mut digits = 0usize;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i <= bytes.len() {
        let c = if i < bytes.len() { bytes[i] } else { b'.' };
        if c == b'.' {
            if digits == 0 || idx >= 4 || val > 255 {
                return None;
            }
            out[idx] = val as u8;
            idx += 1;
            val = 0;
            digits = 0;
        } else if c.is_ascii_digit() {
            val = val * 10 + (c - b'0') as u32;
            digits += 1;
            if val > 255 {
                return None;
            }
        } else {
            return None;
        }
        i += 1;
    }
    if idx == 4 {
        Some(out)
    } else {
        None
    }
}

fn parse_port(s: &str) -> Option<u16> {
    let b = s.as_bytes();
    if b.is_empty() {
        return None;
    }
    let mut v: u32 = 0;
    for &c in b {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as u32;
        if v > 65535 {
            return None;
        }
    }
    if v == 0 {
        None
    } else {
        Some(v as u16)
    }
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    let ip_s = match arg(1) {
        Some(s) => s,
        None => {
            print("usage: tcpclient <ip> <port> [text]\n");
            exit(2);
        }
    };
    let port_s = match arg(2) {
        Some(s) => s,
        None => {
            print("usage: tcpclient <ip> <port> [text]\n");
            exit(2);
        }
    };
    let text = arg(3).unwrap_or("hello-user-socket");
    let ip = match parse_ip(ip_s) {
        Some(v) => v,
        None => {
            print("tcpclient: bad ip\n");
            exit(2);
        }
    };
    let port = match parse_port(port_s) {
        Some(v) => v,
        None => {
            print("tcpclient: bad port\n");
            exit(2);
        }
    };
    print("tcpclient: pid=");
    print_i32(getpid());
    print(" connecting to ");
    print(ip_s);
    print(":");
    print(port_s);
    print("\n");

    let fd = socket(AF_INET as u32, SOCK_STREAM, 0);
    if fd < 0 {
        print("tcpclient: socket failed\n");
        exit(3);
    }
    let addr = SockAddrIn::new(ip, port);
    let cr = connect(fd, &addr);
    print("tcpclient: connect=");
    print_i32(cr);
    print(" fd=");
    print_i32(fd);
    print("\n");
    if cr != 0 {
        close(fd);
        exit(4);
    }
    let s = send(fd, text.as_bytes());
    print("tcpclient: sent=");
    print_i32(s);
    print("\n");
    let mut buf = [0u8; 256];
    let n = recv(fd, &mut buf);
    print("tcpclient: recv=");
    print_i32(n);
    print(" data=");
    if n > 0 {
        write(1, &buf[..n as usize]);
    } else {
        print("<none>");
    }
    print("\n");
    let ok = n > 4 && &buf[..5] == b"ECHO:";
    close(fd);
    print("tcpclient: done ok=");
    print_i32(if ok { 1 } else { 0 });
    print("\n");
    if !ok {
        exit(5);
    }
    exit(0);
}
