// DHCP-клиент: DISCOVER -> OFFER -> REQUEST -> ACK поверх UDP (порты 68/67).

use crate::net;
use crate::pit;

const CLIENT_PORT: u16 = 68;
const SERVER_PORT: u16 = 67;

#[derive(Clone, Copy)]
pub struct Lease {
    pub ip: [u8; 4],
    pub mask: [u8; 4],
    pub gw: [u8; 4],
    pub dns: [u8; 4],
    pub server: [u8; 4],
    pub lease_secs: u32,
}

#[derive(Clone, Copy)]
struct DhcpRx {
    got: bool,
    msg_type: u8,
    xid: u32,
    yiaddr: [u8; 4],
    siaddr: [u8; 4],
    mask: [u8; 4],
    gw: [u8; 4],
    dns: [u8; 4],
    server: [u8; 4],
    lease: u32,
}

const EMPTY_RX: DhcpRx = DhcpRx {
    got: false,
    msg_type: 0,
    xid: 0,
    yiaddr: [0; 4],
    siaddr: [0; 4],
    mask: [0; 4],
    gw: [0; 4],
    dns: [0; 4],
    server: [0; 4],
    lease: 0,
};

static mut RX: DhcpRx = EMPTY_RX;
static mut XID: u32 = 0x4b4f_5348;
static mut BOUND: bool = false;
static mut LAST_LEASE: Lease = Lease {
    ip: [0; 4],
    mask: [0; 4],
    gw: [0; 4],
    dns: [0; 4],
    server: [0; 4],
    lease_secs: 0,
};

fn be16(b: &[u8], off: usize) -> u16 {
    ((b[off] as u16) << 8) | b[off + 1] as u16
}

fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn wr32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_be_bytes());
}

fn build_packet(
    buf: &mut [u8; 320],
    msg_type: u8,
    xid: u32,
    requested: Option<[u8; 4]>,
    server: Option<[u8; 4]>,
    mac: [u8; 6],
) -> usize {
    for b in buf.iter_mut() {
        *b = 0;
    }
    buf[0] = 1; // BOOTREQUEST
    buf[1] = 1; // Ethernet
    buf[2] = 6; // hlen
    buf[3] = 0; // hops
    wr32(buf, 4, xid);
    // flags: broadcast (0x8000), чтобы сервер прислал ответ broadcast-ом
    buf[10] = 0x80;
    buf[11] = 0x00;
    buf[28..34].copy_from_slice(&mac);
    buf[236] = 99;
    buf[237] = 130;
    buf[238] = 83;
    buf[239] = 99;
    let mut i = 240usize;
    buf[i] = 53;
    buf[i + 1] = 1;
    buf[i + 2] = msg_type;
    i += 3;
    buf[i] = 55;
    buf[i + 1] = 4;
    buf[i + 2] = 1; // subnet mask
    buf[i + 3] = 3; // router
    buf[i + 4] = 6; // DNS
    buf[i + 5] = 15; // domain
    i += 6;
    let host = b"kos";
    buf[i] = 12;
    buf[i + 1] = host.len() as u8;
    buf[i + 2..i + 2 + host.len()].copy_from_slice(host);
    i += 2 + host.len();
    if let Some(ip) = requested {
        buf[i] = 50;
        buf[i + 1] = 4;
        buf[i + 2..i + 6].copy_from_slice(&ip);
        i += 6;
    }
    if let Some(srv) = server {
        buf[i] = 54;
        buf[i + 1] = 4;
        buf[i + 2..i + 6].copy_from_slice(&srv);
        i += 6;
    }
    buf[i] = 255;
    i += 1;
    if i < 300 {
        300
    } else {
        i
    }
}

pub fn on_udp(src_ip: [u8; 4], payload: &[u8]) {
    if payload.len() < 240 {
        return;
    }
    if payload[0] != 2 {
        return;
    }
    let xid = rd32(payload, 4);
    unsafe {
        if xid != XID {
            return;
        }
    }
    if payload[236..240] != [99, 130, 83, 99] {
        return;
    }
    let mut rx = DhcpRx {
        got: true,
        msg_type: 0,
        xid,
        yiaddr: [payload[16], payload[17], payload[18], payload[19]],
        siaddr: [payload[20], payload[21], payload[22], payload[23]],
        mask: [0; 4],
        gw: [0; 4],
        dns: [0; 4],
        server: [0; 4],
        lease: 0,
    };
    let mut i = 240usize;
    while i < payload.len() {
        let code = payload[i];
        if code == 0 {
            i += 1;
            continue;
        }
        if code == 255 {
            break;
        }
        if i + 1 >= payload.len() {
            break;
        }
        let l = payload[i + 1] as usize;
        if i + 2 + l > payload.len() {
            break;
        }
        let data = &payload[i + 2..i + 2 + l];
        match code {
            53 if l >= 1 => rx.msg_type = data[0],
            1 if l >= 4 => rx.mask = [data[0], data[1], data[2], data[3]],
            3 if l >= 4 => rx.gw = [data[0], data[1], data[2], data[3]],
            6 if l >= 4 => rx.dns = [data[0], data[1], data[2], data[3]],
            51 if l >= 4 => rx.lease = rd32(data, 0),
            54 if l >= 4 => rx.server = [data[0], data[1], data[2], data[3]],
            _ => {}
        }
        i += 2 + l;
    }
    if rx.msg_type == 0 {
        // Некоторые серверы не кладут option 53 в NAK; считаем это ошибкой.
        rx.msg_type = 6;
    }
    let _ = src_ip;
    unsafe {
        *core::ptr::addr_of_mut!(RX) = rx;
    }
}

fn wait_for(msg_type: u8, timeout_ms: u32) -> bool {
    let start = pit::ticks();
    let need = (timeout_ms + 9) / 10;
    loop {
        net::poll();
        unsafe {
            if (*core::ptr::addr_of!(RX)).got && (*core::ptr::addr_of!(RX)).msg_type == msg_type {
                return true;
            }
        }
        if pit::ticks().wrapping_sub(start) >= need {
            return false;
        }
        core::hint::spin_loop();
    }
}

pub fn run(timeout_ms: u32) -> Result<Lease, &'static str> {
    if !net::is_initialized() {
        return Err("no network interface");
    }
    let mac = net::mac();
    unsafe {
        XID = XID.wrapping_mul(1664525).wrapping_add(1013904223) | 1;
        *core::ptr::addr_of_mut!(RX) = EMPTY_RX;
    }
    let xid = unsafe { *core::ptr::addr_of!(XID) };
    let per_try = (timeout_ms / 3).max(250);
    let mut offered = [0u8; 4];
    let mut got_offer = false;
    for _ in 0..3 {
        let mut buf = [0u8; 320];
        let n = build_packet(&mut buf, 1, xid, None, None, mac);
        net::udp_send_raw([0, 0, 0, 0], CLIENT_PORT, [255, 255, 255, 255], SERVER_PORT, &buf[..n], true);
        if wait_for(2, per_try) {
            unsafe {
                let rx = &*core::ptr::addr_of!(RX);
                offered = rx.yiaddr;
                got_offer = true;
            }
            break;
        }
    }
    if !got_offer {
        return Err("no DHCPOFFER");
    }
    let (server, offered_mask, offered_gw, offered_dns) = unsafe {
        let rx = &*core::ptr::addr_of!(RX);
        let s = if rx.server != [0; 4] { rx.server } else { rx.siaddr };
        (s, rx.mask, rx.gw, rx.dns)
    };
    let mut got_ack = false;
    for _ in 0..3 {
        unsafe {
            (*core::ptr::addr_of_mut!(RX)).got = false;
        }
        let mut buf = [0u8; 320];
        let n = build_packet(&mut buf, 3, xid, Some(offered), Some(server), mac);
        net::udp_send_raw([0, 0, 0, 0], CLIENT_PORT, [255, 255, 255, 255], SERVER_PORT, &buf[..n], true);
        if wait_for(5, per_try) {
            got_ack = true;
            break;
        }
        unsafe {
            let rx = &*core::ptr::addr_of!(RX);
            if rx.got && rx.msg_type == 6 {
                return Err("DHCPNAK");
            }
        }
    }
    if !got_ack {
        return Err("no DHCPACK");
    }
    let rx = unsafe { *core::ptr::addr_of!(RX) };
    let ip = rx.yiaddr;
    let mask = if rx.mask != [0; 4] { rx.mask } else if offered_mask != [0; 4] { offered_mask } else { [255, 255, 255, 0] };
    let gw = if rx.gw != [0; 4] { rx.gw } else if offered_gw != [0; 4] { offered_gw } else { [10, 0, 2, 2] };
    let dns = if rx.dns != [0; 4] { rx.dns } else if offered_dns != [0; 4] { offered_dns } else { [10, 0, 2, 3] };
    let lease = Lease {
        ip,
        mask,
        gw,
        dns,
        server,
        lease_secs: rx.lease,
    };
    net::set_ip_config(ip, mask, gw, dns);
    unsafe {
        *core::ptr::addr_of_mut!(BOUND) = true;
        *core::ptr::addr_of_mut!(LAST_LEASE) = lease;
    }
    Ok(lease)
}

pub fn is_bound() -> bool {
    unsafe { *core::ptr::addr_of!(BOUND) }
}

pub fn last_lease() -> Option<Lease> {
    unsafe {
        if *core::ptr::addr_of!(BOUND) {
            Some(*core::ptr::addr_of!(LAST_LEASE))
        } else {
            None
        }
    }
}
