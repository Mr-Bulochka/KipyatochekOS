// Минимальный TCP-клиент: активное открытие (SYN/SYN-ACK/ACK), передача
// данных с подтверждением, приём в буфер, закрытие FIN/ACK.

use crate::net;
use crate::pit;

const RX_CAP: usize = 4096;

struct TcpConn {
    used: bool,
    state: u8, // 0 closed, 1 syn_sent, 2 established, 3 fin_wait
    local_port: u16,
    remote_ip: [u8; 4],
    remote_port: u16,
    snd_una: u32,
    snd_nxt: u32,
    rcv_nxt: u32,
    peer_closed: bool,
    rst: bool,
    rx_len: usize,
    rx_buf: [u8; RX_CAP],
}

const EMPTY_CONN: TcpConn = TcpConn {
    used: false,
    state: 0,
    local_port: 0,
    remote_ip: [0; 4],
    remote_port: 0,
    snd_una: 0,
    snd_nxt: 0,
    rcv_nxt: 0,
    peer_closed: false,
    rst: false,
    rx_len: 0,
    rx_buf: [0; RX_CAP],
};

static mut CONN: TcpConn = EMPTY_CONN;
static mut RX_SEGMENTS: u32 = 0;
static mut TX_SEGMENTS: u32 = 0;

fn be16(b: &[u8], off: usize) -> u16 {
    ((b[off] as u16) << 8) | b[off + 1] as u16
}

fn be32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0usize;
    while i + 1 < data.len() {
        sum += ((data[i] as u32) << 8) | data[i + 1] as u32;
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn tcp_checksum(src: [u8; 4], dst: [u8; 4], seg: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    sum += ((src[0] as u32) << 8) | src[1] as u32;
    sum += ((src[2] as u32) << 8) | src[3] as u32;
    sum += ((dst[0] as u32) << 8) | dst[1] as u32;
    sum += ((dst[2] as u32) << 8) | dst[3] as u32;
    sum += 6u32; // protocol TCP
    sum += seg.len() as u32;
    let mut i = 0usize;
    while i + 1 < seg.len() {
        sum += ((seg[i] as u32) << 8) | seg[i + 1] as u32;
        i += 2;
    }
    if i < seg.len() {
        sum += (seg[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn send_segment(flags: u8, seq: u32, ack: u32, payload: &[u8]) -> bool {
    let conn = unsafe { &*core::ptr::addr_of!(CONN) };
    if !conn.used {
        return false;
    }
    let total = 20 + payload.len();
    if total > 1460 {
        return false;
    }
    let mut seg = [0u8; 1460];
    seg[0..2].copy_from_slice(&conn.local_port.to_be_bytes());
    seg[2..4].copy_from_slice(&conn.remote_port.to_be_bytes());
    seg[4..8].copy_from_slice(&seq.to_be_bytes());
    seg[8..12].copy_from_slice(&ack.to_be_bytes());
    seg[12] = 0x50; // data offset 5
    seg[13] = flags;
    seg[14..16].copy_from_slice(&8192u16.to_be_bytes());
    seg[16] = 0;
    seg[17] = 0;
    seg[18] = 0;
    seg[19] = 0;
    seg[20..20 + payload.len()].copy_from_slice(payload);
    let src = net::our_ip();
    let csum = tcp_checksum(src, conn.remote_ip, &seg[..total]);
    seg[16..18].copy_from_slice(&csum.to_be_bytes());
    let ok = net::send_ip_segment(conn.remote_ip, 6, &seg[..total]);
    if ok {
        unsafe {
            RX_SEGMENTS = RX_SEGMENTS;
            TX_SEGMENTS = TX_SEGMENTS.wrapping_add(1);
        }
    }
    ok
}

fn send_ack() {
    let conn = unsafe { &*core::ptr::addr_of!(CONN) };
    let _ = send_segment(0x10, conn.snd_nxt, conn.rcv_nxt, &[]);
}

pub fn handle(src_ip: [u8; 4], pkt: &[u8]) {
    if pkt.len() < 20 {
        return;
    }
    let conn = unsafe { &mut *core::ptr::addr_of_mut!(CONN) };
    if !conn.used {
        return;
    }
    if src_ip != conn.remote_ip {
        return;
    }
    let sport = be16(pkt, 0);
    let dport = be16(pkt, 2);
    if dport != conn.local_port || sport != conn.remote_port {
        return;
    }
    if tcp_checksum(src_ip, net::our_ip(), pkt) != 0 {
        return;
    }
    unsafe {
        RX_SEGMENTS = RX_SEGMENTS.wrapping_add(1);
    }
    let seq = be32(pkt, 4);
    let ack = be32(pkt, 8);
    let doff = ((pkt[12] >> 4) as usize) * 4;
    if doff < 20 || doff > pkt.len() {
        return;
    }
    let flags = pkt[13];
    let data = &pkt[doff..];
    if flags & 0x04 != 0 {
        conn.rst = true;
        conn.state = 5;
        return;
    }
    if flags & 0x02 != 0 && flags & 0x10 != 0 {
        if conn.state == 1 && ack == conn.snd_nxt {
            conn.snd_una = ack;
            conn.rcv_nxt = seq.wrapping_add(1);
            conn.state = 2;
            send_ack();
        }
        return;
    }
    if conn.state >= 2 {
        if flags & 0x10 != 0 {
            if ack.wrapping_sub(conn.snd_una) < 0x8000_0000 && ack.wrapping_sub(conn.snd_nxt) <= 0 {
                if ack.wrapping_sub(conn.snd_una) < 0x8000_0000 {
                    conn.snd_una = ack;
                }
            }
        }
        if !data.is_empty() {
            if seq == conn.rcv_nxt {
                let space = RX_CAP - conn.rx_len;
                let n = data.len().min(space);
                conn.rx_buf[conn.rx_len..conn.rx_len + n].copy_from_slice(&data[..n]);
                conn.rx_len += n;
                conn.rcv_nxt = conn.rcv_nxt.wrapping_add(data.len() as u32);
                send_ack();
            } else {
                send_ack();
            }
        }
        if flags & 0x01 != 0 {
            if seq.wrapping_add(data.len() as u32) == conn.rcv_nxt {
                conn.rcv_nxt = conn.rcv_nxt.wrapping_add(1);
                conn.peer_closed = true;
                send_ack();
            }
        }
    }
}

fn wait_state(timeout_ms: u32) -> bool {
    let start = pit::ticks();
    let need = (timeout_ms + 9) / 10;
    loop {
        net::poll();
        let done = unsafe {
            let c = &*core::ptr::addr_of!(CONN);
            c.state == 2 || c.rst || c.state == 5
        };
        if done {
            return true;
        }
        if pit::ticks().wrapping_sub(start) >= need {
            return false;
        }
        core::hint::spin_loop();
    }
}

pub fn connect(dst_ip: [u8; 4], dst_port: u16, timeout_ms: u32) -> Result<(), &'static str> {
    if !net::is_initialized() {
        return Err("no network interface");
    }
    if net::our_ip() == [0; 4] {
        return Err("no IP address");
    }
    unsafe {
        let c = &mut *core::ptr::addr_of_mut!(CONN);
        *c = EMPTY_CONN;
        c.used = true;
        c.state = 1;
        c.local_port = 49152 + (pit::uptime_ms() % 10000) as u16;
        c.remote_ip = dst_ip;
        c.remote_port = dst_port;
        let iss = pit::uptime_ms().wrapping_mul(2654435761) ^ 0x5a5a_5a5a;
        c.snd_una = iss;
        c.snd_nxt = iss.wrapping_add(1);
        c.rcv_nxt = 0;
        c.peer_closed = false;
        c.rst = false;
        c.rx_len = 0;
    }
    let iss = unsafe { (*core::ptr::addr_of!(CONN)).snd_una };
    let per_try = (timeout_ms / 3).max(300);
    for _ in 0..3 {
        if !send_segment(0x02, iss, 0, &[]) {
            unsafe {
                (*core::ptr::addr_of_mut!(CONN)).used = false;
            }
            return Err("ARP/send failed");
        }
        if wait_state(per_try) {
            let c = unsafe { &*core::ptr::addr_of!(CONN) };
            if c.state == 2 {
                return Ok(());
            }
            if c.rst || c.state == 5 {
                unsafe {
                    (*core::ptr::addr_of_mut!(CONN)).used = false;
                }
                return Err("connection refused");
            }
        }
    }
    unsafe {
        (*core::ptr::addr_of_mut!(CONN)).used = false;
    }
    Err("connect timeout")
}

pub fn send(data: &[u8]) -> Result<usize, &'static str> {
    let c = unsafe { &mut *core::ptr::addr_of_mut!(CONN) };
    if !c.used || c.state != 2 {
        return Err("not connected");
    }
    let mut off = 0usize;
    while off < data.len() {
        let chunk = (data.len() - off).min(1400);
        let seq = c.snd_nxt;
        let target = seq.wrapping_add(chunk as u32);
        c.snd_nxt = target;
        let mut acked = false;
        for attempt in 0..2 {
            if !send_segment(0x18, seq, c.rcv_nxt, &data[off..off + chunk]) {
                return Err("send failed");
            }
            let start = pit::ticks();
            let need = 150; // 1.5 c
            loop {
                net::poll();
                let c2 = unsafe { &*core::ptr::addr_of!(CONN) };
                if c2.rst {
                    return Err("connection reset");
                }
                if c2.snd_una.wrapping_sub(target) < 0x8000_0000 {
                    acked = true;
                    break;
                }
                if pit::ticks().wrapping_sub(start) >= need {
                    break;
                }
                core::hint::spin_loop();
            }
            if acked {
                break;
            }
            if attempt == 1 {
                return Err("send timeout");
            }
        }
        off += chunk;
    }
    Ok(off)
}

pub fn recv(out: &mut [u8], timeout_ms: u32) -> Result<usize, &'static str> {
    let start = pit::ticks();
    let need = (timeout_ms + 9) / 10;
    loop {
        net::poll();
        let c = unsafe { &mut *core::ptr::addr_of_mut!(CONN) };
        if c.rx_len > 0 {
            let n = out.len().min(c.rx_len);
            out[..n].copy_from_slice(&c.rx_buf[..n]);
            for i in n..c.rx_len {
                c.rx_buf[i - n] = c.rx_buf[i];
            }
            c.rx_len -= n;
            return Ok(n);
        }
        if c.peer_closed || c.state == 5 || c.rst {
            return Ok(0);
        }
        if !c.used {
            return Ok(0);
        }
        if pit::ticks().wrapping_sub(start) >= need {
            return Err("recv timeout");
        }
        core::hint::spin_loop();
    }
}

pub fn close() {
    let c = unsafe { &mut *core::ptr::addr_of_mut!(CONN) };
    if c.used && c.state == 2 {
        let seq = c.snd_nxt;
        let _ = send_segment(0x11, seq, c.rcv_nxt, &[]);
        c.snd_nxt = seq.wrapping_add(1);
        c.state = 3;
        let start = pit::ticks();
        while pit::ticks().wrapping_sub(start) < 30 {
            net::poll();
            core::hint::spin_loop();
        }
    }
    c.used = false;
    c.state = 0;
}

pub fn stats() -> (u32, u32) {
    unsafe {
        (
            *core::ptr::addr_of!(RX_SEGMENTS),
            *core::ptr::addr_of!(TX_SEGMENTS),
        )
    }
}
