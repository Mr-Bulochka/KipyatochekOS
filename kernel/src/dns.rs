// DNS-клиент: UDP-запрос A-записи на порт 53, разбор ответа с compression pointers.

use crate::net;
use crate::pit;

pub const DNS_PORT: u16 = 5353;

struct DnsRx {
    got: bool,
    id: u16,
    len: usize,
    buf: [u8; 512],
}

const EMPTY_RX: DnsRx = DnsRx {
    got: false,
    id: 0,
    len: 0,
    buf: [0; 512],
};

static mut RX: DnsRx = EMPTY_RX;
static mut NEXT_ID: u16 = 0x1234;

fn be16(b: &[u8], off: usize) -> u16 {
    ((b[off] as u16) << 8) | b[off + 1] as u16
}

pub fn on_udp(payload: &[u8]) {
    if payload.len() < 12 {
        return;
    }
    unsafe {
        let rx = &mut *core::ptr::addr_of_mut!(RX);
        rx.id = be16(payload, 0);
        let n = payload.len().min(512);
        rx.buf[..n].copy_from_slice(&payload[..n]);
        rx.len = n;
        rx.got = true;
    }
}

fn skip_name(buf: &[u8], mut pos: usize) -> usize {
    loop {
        if pos >= buf.len() {
            return pos;
        }
        let b = buf[pos];
        if b == 0 {
            return pos + 1;
        }
        if b & 0xC0 == 0xC0 {
            return pos + 2;
        }
        if b & 0xC0 != 0 {
            return pos + 1;
        }
        pos += 1 + b as usize;
    }
}

fn parse_response(buf: &[u8], id: u16) -> Result<[u8; 4], &'static str> {
    if buf.len() < 12 {
        return Err("short DNS response");
    }
    if be16(buf, 0) != id {
        return Err("DNS id mismatch");
    }
    let flags = be16(buf, 2);
    if flags & 0x8000 == 0 {
        return Err("not a DNS response");
    }
    let rcode = flags & 0x0F;
    if rcode != 0 {
        return Err("DNS name error");
    }
    let qd = be16(buf, 4) as usize;
    let an = be16(buf, 6) as usize;
    let mut pos = 12usize;
    for _ in 0..qd {
        pos = skip_name(buf, pos);
        if pos + 4 > buf.len() {
            return Err("bad question");
        }
        pos += 4;
    }
    for _ in 0..an {
        pos = skip_name(buf, pos);
        if pos + 10 > buf.len() {
            return Err("bad answer");
        }
        let rtype = be16(buf, pos);
        let rclass = be16(buf, pos + 2);
        let rdlen = be16(buf, pos + 8) as usize;
        let rdata = pos + 10;
        if rdata + rdlen > buf.len() {
            return Err("bad rdata");
        }
        if rtype == 1 && rclass == 1 && rdlen == 4 {
            return Ok([buf[rdata], buf[rdata + 1], buf[rdata + 2], buf[rdata + 3]]);
        }
        pos = rdata + rdlen;
    }
    Err("no A record")
}

pub fn resolve(name: &str, timeout_ms: u32) -> Result<[u8; 4], &'static str> {
    if !net::is_initialized() {
        return Err("no network interface");
    }
    let server = net::dns_server();
    if server == [0; 4] {
        return Err("no DNS server configured");
    }
    if name.is_empty() || name.len() > 200 {
        return Err("bad name");
    }
    let id = unsafe {
        NEXT_ID = NEXT_ID.wrapping_add(1);
        NEXT_ID
    };
    let mut q = [0u8; 256];
    q[0..2].copy_from_slice(&id.to_be_bytes());
    q[2] = 0x01; // RD
    q[3] = 0x00;
    q[4] = 0x00;
    q[5] = 0x01; // QDCOUNT=1
    let mut pos = 12usize;
    for label in name.split('.') {
        if label.is_empty() {
            continue;
        }
        if label.len() > 63 || pos + 1 + label.len() + 5 > q.len() {
            return Err("name too long");
        }
        q[pos] = label.len() as u8;
        pos += 1;
        q[pos..pos + label.len()].copy_from_slice(label.as_bytes());
        pos += label.len();
    }
    q[pos] = 0;
    pos += 1;
    q[pos] = 0;
    q[pos + 1] = 1; // A
    q[pos + 2] = 0;
    q[pos + 3] = 1; // IN
    pos += 4;
    let query = &q[..pos];
    let per_try = (timeout_ms / 2).max(300);
    for _ in 0..2 {
        unsafe {
            let rx = &mut *core::ptr::addr_of_mut!(RX);
            rx.got = false;
            rx.id = id;
        }
        if !net::udp_send(DNS_PORT, server, 53, query) {
            return Err("send failed");
        }
        let start = pit::ticks();
        let need = (per_try + 9) / 10;
        loop {
            net::poll();
            let got = unsafe { (*core::ptr::addr_of!(RX)).got && (*core::ptr::addr_of!(RX)).id == id };
            if got {
                let rx = unsafe { &*core::ptr::addr_of!(RX) };
                return parse_response(&rx.buf[..rx.len], id);
            }
            if pit::ticks().wrapping_sub(start) >= need {
                break;
            }
            core::hint::spin_loop();
        }
    }
    Err("DNS timeout")
}
