// Пользовательские сокеты: TCP (connect/bind/listen/accept/send/recv),
// UDP (bind/connect/sendto/recvfrom), loopback через net.rs.
// Таблица сокетов одна на ядро; дескрипторы ссылаются на сокет через
// FdKind::Socket, dup/fork увеличивают refs, close уменьшает и закрывает
// соединение (FIN/RST), когда ссылок не осталось.

use crate::net;
use crate::pit;

pub const AF_INET: u16 = 2;
pub const SOCK_STREAM: u32 = 1;
pub const SOCK_DGRAM: u32 = 2;

const MAX_SOCKS: usize = 16;
const RX_CAP: usize = 4096;
const TX_CAP: usize = 1400;
const ACCEPT_Q: usize = 4;
const UDP_DG: usize = 2;
const UDP_DG_CAP: usize = 1024;
const SYN_RETRY_TICKS: u32 = 30; // 300 мс
const SEND_RETRY_TICKS: u32 = 150; // 1.5 с
const CLOSE_TIMEOUT_TICKS: u32 = 200; // 2 с

#[derive(Clone, Copy, PartialEq)]
pub enum SockKind {
    None,
    Tcp,
    Udp,
}

#[derive(Clone, Copy, PartialEq)]
enum TcpState {
    Closed,
    Listen,
    SynSent,
    SynRecv,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    LastAck,
    TimeWait,
}

#[derive(Clone, Copy)]
pub struct Addr {
    pub ip: [u8; 4],
    pub port: u16,
}

#[derive(Clone, Copy)]
struct Sock {
    used: bool,
    refs: u32,
    kind: SockKind,
    state: TcpState,
    local_ip: [u8; 4],
    local_port: u16,
    remote_ip: [u8; 4],
    remote_port: u16,
    connected: bool,
    snd_una: u32,
    snd_nxt: u32,
    rcv_nxt: u32,
    peer_closed: bool,
    rst: bool,
    rx_buf: [u8; RX_CAP],
    rx_head: u16,
    rx_len: u16,
    parent_listen: i16,
    backlog: u8,
    accept_q: [i16; ACCEPT_Q],
    accept_len: u8,
    start_tick: u32,
    timeout_ticks: u32,
    last_tx_tick: u32,
    tx_attempts: u8,
    syn_seq: u32,
    tx_buf: [u8; TX_CAP],
    tx_len: u16,
    tx_active: bool,
    tx_target: u32,
    tx_last_tick: u32,
    close_tick: u32,
    dg_len: [u16; UDP_DG],
    dg_src_ip: [[u8; 4]; UDP_DG],
    dg_src_port: [u16; UDP_DG],
    dg_buf: [[u8; UDP_DG_CAP]; UDP_DG],
    dg_count: u8,
}

const EMPTY_SOCK: Sock = Sock {
    used: false,
    refs: 0,
    kind: SockKind::None,
    state: TcpState::Closed,
    local_ip: [0; 4],
    local_port: 0,
    remote_ip: [0; 4],
    remote_port: 0,
    connected: false,
    snd_una: 0,
    snd_nxt: 0,
    rcv_nxt: 0,
    peer_closed: false,
    rst: false,
    rx_buf: [0; RX_CAP],
    rx_head: 0,
    rx_len: 0,
    parent_listen: -1,
    backlog: 0,
    accept_q: [-1; ACCEPT_Q],
    accept_len: 0,
    start_tick: 0,
    timeout_ticks: 0,
    last_tx_tick: 0,
    tx_attempts: 0,
    syn_seq: 0,
    tx_buf: [0; TX_CAP],
    tx_len: 0,
    tx_active: false,
    tx_target: 0,
    tx_last_tick: 0,
    close_tick: 0,
    dg_len: [0; UDP_DG],
    dg_src_ip: [[0; 4]; UDP_DG],
    dg_src_port: [0; UDP_DG],
    dg_buf: [[0; UDP_DG_CAP]; UDP_DG],
    dg_count: 0,
};

static mut SOCKS: [Sock; MAX_SOCKS] = [EMPTY_SOCK; MAX_SOCKS];
static mut NEXT_PORT: u16 = 49152;
static mut TCP_RX_SEGS: u32 = 0;
static mut TCP_TX_SEGS: u32 = 0;
static mut TCP_RX_BYTES: u32 = 0;
static mut TCP_TX_BYTES: u32 = 0;
static mut UDP_RX_DGRAMS: u32 = 0;
static mut UDP_TX_DGRAMS: u32 = 0;

fn socks() -> &'static mut [Sock; MAX_SOCKS] {
    unsafe { &mut *core::ptr::addr_of_mut!(SOCKS) }
}

fn free_id(id: usize) {
    if id < MAX_SOCKS {
        socks()[id] = EMPTY_SOCK;
    }
}

fn be16(b: &[u8], off: usize) -> u16 {
    ((b[off] as u16) << 8) | b[off + 1] as u16
}

fn be32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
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

fn new_iss(id: usize) -> u32 {
    pit::uptime_ms()
        .wrapping_mul(2654435761)
        .wrapping_add(0x5a5a_5a5a)
        .wrapping_add((id as u32).wrapping_mul(0x9e37_79b9))
        ^ pit::ticks()
}

/// Отправляет TCP-сегмент с произвольными адресами (включая loopback).
fn send_seg(
    src: [u8; 4],
    dst: [u8; 4],
    sport: u16,
    dport: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    window: u16,
    payload: &[u8],
) -> bool {
    let total = 20 + payload.len();
    if total > 1460 {
        return false;
    }
    let mut seg = [0u8; 1460];
    seg[0..2].copy_from_slice(&sport.to_be_bytes());
    seg[2..4].copy_from_slice(&dport.to_be_bytes());
    seg[4..8].copy_from_slice(&seq.to_be_bytes());
    seg[8..12].copy_from_slice(&ack.to_be_bytes());
    seg[12] = 0x50; // data offset 5
    seg[13] = flags;
    seg[14..16].copy_from_slice(&window.to_be_bytes());
    seg[20..20 + payload.len()].copy_from_slice(payload);
    let csum = tcp_checksum(src, dst, &seg[..total]);
    seg[16..18].copy_from_slice(&csum.to_be_bytes());
    let ok = net::send_ip_segment_from(src, dst, 6, &seg[..total]);
    if ok {
        unsafe {
            TCP_TX_SEGS = TCP_TX_SEGS.wrapping_add(1);
            if !payload.is_empty() {
                TCP_TX_BYTES = TCP_TX_BYTES.wrapping_add(payload.len() as u32);
            }
        }
    }
    ok
}

fn sock_endpoint(id: usize) -> Option<([u8; 4], [u8; 4], u16, u16, u32, u32)> {
    if id >= MAX_SOCKS {
        return None;
    }
    let s = &socks()[id];
    if !s.used {
        return None;
    }
    let src = if s.local_ip == [0; 4] {
        net::our_ip()
    } else {
        s.local_ip
    };
    Some((
        src,
        s.remote_ip,
        s.local_port,
        s.remote_port,
        s.snd_nxt,
        s.rcv_nxt,
    ))
}

fn sock_send(id: usize, flags: u8, seq: u32, ack: u32, payload: &[u8]) -> bool {
    let (src, dst, sport, dport, _, _) = match sock_endpoint(id) {
        Some(v) => v,
        None => return false,
    };
    send_seg(src, dst, sport, dport, seq, ack, flags, RX_CAP as u16, payload)
}

fn send_ack(id: usize) {
    let (seq, ack) = {
        let s = &socks()[id];
        (s.snd_nxt, s.rcv_nxt)
    };
    let _ = sock_send(id, 0x10, seq, ack, &[]);
}

fn tcp_port_busy(port: u16, except: usize) -> bool {
    let tbl = socks();
    for (i, s) in tbl.iter().enumerate() {
        if i == except || !s.used || s.kind != SockKind::Tcp {
            continue;
        }
        if s.local_port == port && s.state != TcpState::Closed {
            return true;
        }
    }
    false
}

fn udp_port_busy(port: u16, except: usize) -> bool {
    let tbl = socks();
    for (i, s) in tbl.iter().enumerate() {
        if i == except || !s.used || s.kind != SockKind::Udp {
            continue;
        }
        if s.local_port == port {
            return true;
        }
    }
    false
}

fn alloc_ephemeral() -> u16 {
    unsafe {
        let mut p = NEXT_PORT;
        for _ in 0..20000 {
            if p < 49152 {
                p = 49152;
            }
            let busy = tcp_port_busy(p, usize::MAX) || udp_port_busy(p, usize::MAX);
            NEXT_PORT = if p == 65535 { 49152 } else { p + 1 };
            if !busy {
                return p;
            }
            p = NEXT_PORT;
        }
    }
    49152
}

fn alloc_sock(kind: SockKind) -> Option<usize> {
    let tbl = socks();
    for i in 0..MAX_SOCKS {
        if !tbl[i].used {
            tbl[i] = EMPTY_SOCK;
            tbl[i].used = true;
            tbl[i].refs = 1;
            tbl[i].kind = kind;
            tbl[i].parent_listen = -1;
            for q in tbl[i].accept_q.iter_mut() {
                *q = -1;
            }
            return Some(i);
        }
    }
    None
}

/// Создаёт сокет (refs = 1) для файлового дескриптора или ядра.
pub fn create(kind: u32) -> Option<usize> {
    let k = match kind {
        SOCK_STREAM => SockKind::Tcp,
        SOCK_DGRAM => SockKind::Udp,
        _ => return None,
    };
    alloc_sock(k)
}

pub fn kind_of(id: usize) -> Option<SockKind> {
    if id >= MAX_SOCKS {
        return None;
    }
    let s = &socks()[id];
    if s.used {
        Some(s.kind)
    } else {
        None
    }
}

pub fn ref_sock(id: usize) {
    if id >= MAX_SOCKS {
        return;
    }
    let s = &mut socks()[id];
    if s.used {
        s.refs = s.refs.saturating_add(1);
    }
}

/// Освобождает одну ссылку; при последней ссылке закрывает сокет.
pub fn unref(id: usize) {
    if id >= MAX_SOCKS {
        return;
    }
    let (used, refs, kind, st) = {
        let s = &socks()[id];
        (s.used, s.refs, s.kind, s.state)
    };
    if !used || refs == 0 {
        return;
    }
    if refs > 1 {
        socks()[id].refs = refs - 1;
        return;
    }
    socks()[id].refs = 0;
    if kind != SockKind::Tcp {
        free_id(id);
        return;
    }
    if st == TcpState::Listen {
        let q = socks()[id].accept_q;
        let n = socks()[id].accept_len as usize;
        free_id(id);
        for i in 0..n {
            if q[i] >= 0 {
                unref(q[i] as usize);
            }
        }
        return;
    }
    if st == TcpState::Closed {
        free_id(id);
        return;
    }
    let (local_ip, local_port, remote_ip, remote_port, snd_nxt, rcv_nxt) = {
        let s = &socks()[id];
        (
            s.local_ip,
            s.local_port,
            s.remote_ip,
            s.remote_port,
            s.snd_nxt,
            s.rcv_nxt,
        )
    };
    let src = if local_ip == [0; 4] {
        net::our_ip()
    } else {
        local_ip
    };
    match st {
        TcpState::SynSent => free_id(id),
        TcpState::SynRecv => {
            let _ = send_seg(
                src,
                remote_ip,
                local_port,
                remote_port,
                0,
                rcv_nxt,
                0x14,
                0,
                &[],
            );
            free_id(id);
        }
        TcpState::Established | TcpState::CloseWait => {
            let _ = send_seg(
                src,
                remote_ip,
                local_port,
                remote_port,
                snd_nxt,
                rcv_nxt,
                0x11,
                RX_CAP as u16,
                &[],
            );
            let s = &mut socks()[id];
            if s.used {
                s.snd_nxt = snd_nxt.wrapping_add(1);
                s.state = if st == TcpState::CloseWait {
                    TcpState::LastAck
                } else {
                    TcpState::FinWait1
                };
                s.close_tick = pit::ticks();
            }
        }
        _ => {
            let s = &mut socks()[id];
            if s.used {
                s.close_tick = pit::ticks();
            }
        }
    }
}

/// Убирает осиротевшие закрытые сокеты (refs == 0) по таймауту.
pub fn reap() {
    let now = pit::ticks();
    let tbl = socks();
    for i in 0..MAX_SOCKS {
        if !tbl[i].used || tbl[i].refs != 0 {
            continue;
        }
        if tbl[i].kind != SockKind::Tcp {
            tbl[i] = EMPTY_SOCK;
            continue;
        }
        let expired = now.wrapping_sub(tbl[i].close_tick) >= CLOSE_TIMEOUT_TICKS;
        let done = match tbl[i].state {
            TcpState::Closed | TcpState::TimeWait => true,
            _ => expired,
        };
        if done {
            tbl[i] = EMPTY_SOCK;
        }
    }
}

// --- TCP: обработка входящих сегментов ---

pub fn on_tcp(src_ip: [u8; 4], dst_ip: [u8; 4], pkt: &[u8]) {
    if pkt.len() < 20 {
        return;
    }
    if tcp_checksum(src_ip, dst_ip, pkt) != 0 {
        return;
    }
    let sport = be16(pkt, 0);
    let dport = be16(pkt, 2);
    let seq = be32(pkt, 4);
    let ack = be32(pkt, 8);
    let doff = ((pkt[12] >> 4) as usize) * 4;
    if doff < 20 || doff > pkt.len() {
        return;
    }
    let flags = pkt[13];
    let data = &pkt[doff..];
    unsafe {
        TCP_RX_SEGS = TCP_RX_SEGS.wrapping_add(1);
    }
    let mut found: i16 = -1;
    let mut listener: i16 = -1;
    {
        let tbl = socks();
        for i in 0..MAX_SOCKS {
            let s = &tbl[i];
            if !s.used || s.kind != SockKind::Tcp {
                continue;
            }
            if s.state == TcpState::Listen {
                if s.local_port == dport && (s.local_ip == [0; 4] || s.local_ip == dst_ip) {
                    if listener < 0 {
                        listener = i as i16;
                    }
                }
            } else if s.state != TcpState::Closed {
                if s.local_port == dport
                    && s.remote_port == sport
                    && s.remote_ip == src_ip
                    && (s.local_ip == dst_ip || s.local_ip == [0; 4])
                {
                    found = i as i16;
                    break;
                }
            }
        }
    }
    if found < 0 {
        if listener < 0 {
            if flags & 0x02 != 0 && flags & 0x10 == 0 {
                let _ = send_seg(
                    dst_ip,
                    src_ip,
                    dport,
                    sport,
                    0,
                    seq.wrapping_add(1),
                    0x14,
                    0,
                    &[],
                );
            }
            return;
        }
        let lid = listener as usize;
        if flags & 0x02 != 0 && flags & 0x10 == 0 {
            let (can, backlog) = {
                let s = &socks()[lid];
                (
                    s.used && s.state == TcpState::Listen && (s.accept_len as usize) < ACCEPT_Q,
                    (s.backlog as usize).max(1),
                )
            };
            if !can || (socks()[lid].accept_len as usize) >= backlog {
                let _ = send_seg(
                    dst_ip,
                    src_ip,
                    dport,
                    sport,
                    0,
                    seq.wrapping_add(1),
                    0x14,
                    0,
                    &[],
                );
                return;
            }
            let child = match alloc_sock(SockKind::Tcp) {
                Some(c) => c,
                None => {
                    let _ = send_seg(
                        dst_ip,
                        src_ip,
                        dport,
                        sport,
                        0,
                        seq.wrapping_add(1),
                        0x14,
                        0,
                        &[],
                    );
                    return;
                }
            };
            let iss = new_iss(child);
            {
                let s = &mut socks()[child];
                s.state = TcpState::SynRecv;
                s.local_ip = dst_ip;
                s.local_port = dport;
                s.remote_ip = src_ip;
                s.remote_port = sport;
                s.rcv_nxt = seq.wrapping_add(1);
                s.snd_una = iss;
                s.snd_nxt = iss.wrapping_add(1);
                s.syn_seq = iss;
                s.parent_listen = listener;
                s.refs = 1;
            }
            let _ = send_seg(
                dst_ip,
                src_ip,
                dport,
                sport,
                iss,
                seq.wrapping_add(1),
                0x12,
                RX_CAP as u16,
                &[],
            );
        }
        return;
    }
    let id = found as usize;
    let state = socks()[id].state;
    if flags & 0x04 != 0 {
        let s = &mut socks()[id];
        s.rst = true;
        s.peer_closed = true;
        s.tx_active = false;
        if s.state == TcpState::SynSent || s.state == TcpState::SynRecv {
            s.state = TcpState::Closed;
        }
        return;
    }
    if state == TcpState::SynSent {
        let snd_nxt = socks()[id].snd_nxt;
        if flags & 0x12 == 0x12 && ack == snd_nxt {
            {
                let s = &mut socks()[id];
                s.rcv_nxt = seq.wrapping_add(1);
                s.snd_una = ack;
                s.state = TcpState::Established;
            }
            send_ack(id);
        }
        return;
    }
    if state == TcpState::SynRecv {
        if flags & 0x02 != 0 && flags & 0x10 == 0 {
            let (iss, rcv) = {
                let s = &socks()[id];
                (s.syn_seq, s.rcv_nxt)
            };
            let _ = send_seg(
                dst_ip, src_ip, dport, sport, iss, rcv, 0x12, RX_CAP as u16, &[],
            );
            return;
        }
        let snd_nxt = socks()[id].snd_nxt;
        if flags & 0x10 != 0 && flags & 0x02 == 0 && ack == snd_nxt {
            let parent = socks()[id].parent_listen;
            {
                let s = &mut socks()[id];
                s.snd_una = ack;
                s.state = TcpState::Established;
            }
            let mut queued = false;
            if parent >= 0 {
                let p = parent as usize;
                let tbl = socks();
                if tbl[p].used
                    && tbl[p].kind == SockKind::Tcp
                    && tbl[p].state == TcpState::Listen
                {
                    let bl = (tbl[p].backlog as usize).max(1).min(ACCEPT_Q);
                    if (tbl[p].accept_len as usize) < bl {
                        let idx = tbl[p].accept_len as usize;
                        tbl[p].accept_q[idx] = id as i16;
                        tbl[p].accept_len += 1;
                        queued = true;
                    }
                }
            }
            if !queued {
                let _ = send_seg(
                    dst_ip,
                    src_ip,
                    dport,
                    sport,
                    0,
                    seq.wrapping_add(1),
                    0x14,
                    0,
                    &[],
                );
                free_id(id);
            }
        }
        return;
    }

    let mut snd_una = socks()[id].snd_una;
    let snd_nxt = socks()[id].snd_nxt;
    let mut rcv_nxt = socks()[id].rcv_nxt;
    let mut tx_active = socks()[id].tx_active;
    let tx_target = socks()[id].tx_target;
    let mut peer_closed = socks()[id].peer_closed;
    let mut state = socks()[id].state;
    let mut ack_needed = false;

    if flags & 0x10 != 0 {
        if ack.wrapping_sub(snd_una) < 0x8000_0000 && ack.wrapping_sub(snd_nxt) <= 0 {
            snd_una = ack;
        }
        if tx_active && snd_una.wrapping_sub(tx_target) < 0x8000_0000 {
            tx_active = false;
        }
        if state == TcpState::FinWait1 && ack == snd_nxt {
            state = TcpState::FinWait2;
        }
        if state == TcpState::LastAck && ack == snd_nxt {
            state = TcpState::Closed;
        }
    }

    if !data.is_empty()
        && matches!(
            state,
            TcpState::Established | TcpState::FinWait1 | TcpState::FinWait2
        )
    {
        if seq == rcv_nxt {
            let space = RX_CAP - socks()[id].rx_len as usize;
            let n = data.len().min(space);
            if n > 0 {
                let s = &mut socks()[id];
                let head = s.rx_head as usize;
                let len = s.rx_len as usize;
                for i in 0..n {
                    s.rx_buf[(head + len + i) % RX_CAP] = data[i];
                }
                s.rx_len = (len + n) as u16;
                rcv_nxt = rcv_nxt.wrapping_add(n as u32);
                unsafe {
                    TCP_RX_BYTES = TCP_RX_BYTES.wrapping_add(n as u32);
                }
            }
            ack_needed = true;
        } else {
            ack_needed = true;
        }
    }

    if flags & 0x01 != 0 {
        let fin_seq = seq.wrapping_add(data.len() as u32);
        if fin_seq == rcv_nxt && !peer_closed {
            rcv_nxt = rcv_nxt.wrapping_add(1);
            peer_closed = true;
            ack_needed = true;
            state = match state {
                TcpState::Established => TcpState::CloseWait,
                TcpState::FinWait1 => TcpState::TimeWait,
                TcpState::FinWait2 => TcpState::TimeWait,
                other => other,
            };
        } else {
            ack_needed = true;
        }
    }

    {
        let s = &mut socks()[id];
        if s.used {
            s.snd_una = snd_una;
            s.snd_nxt = snd_nxt;
            s.rcv_nxt = rcv_nxt;
            s.state = state;
            s.tx_active = tx_active;
            s.peer_closed = peer_closed;
        }
    }
    if ack_needed {
        send_ack(id);
    }
}

// --- TCP: API для системных вызовов и команды tcp ---

pub enum AcceptResult {
    Accepted(usize),
    Pending,
    Error,
}

pub fn accept_try(listener: usize) -> AcceptResult {
    if listener >= MAX_SOCKS {
        return AcceptResult::Error;
    }
    loop {
        let (valid, n) = {
            let s = &socks()[listener];
            (s.used && s.kind == SockKind::Tcp && s.state == TcpState::Listen, s.accept_len as usize)
        };
        if !valid {
            return AcceptResult::Error;
        }
        if n == 0 {
            return AcceptResult::Pending;
        }
        let child = {
            let s = &mut socks()[listener];
            let n = s.accept_len as usize;
            let c = s.accept_q[0];
            for i in 1..n {
                s.accept_q[i - 1] = s.accept_q[i];
            }
            s.accept_q[n - 1] = -1;
            s.accept_len -= 1;
            c
        };
        if child >= 0 {
            let cid = child as usize;
            if cid < MAX_SOCKS && socks()[cid].used {
                return AcceptResult::Accepted(cid);
            }
        }
    }
}

pub fn peer_addr(id: usize) -> Option<([u8; 4], u16)> {
    if id >= MAX_SOCKS {
        return None;
    }
    let s = &socks()[id];
    if s.used {
        Some((s.remote_ip, s.remote_port))
    } else {
        None
    }
}

pub enum ConnectResult {
    Pending,
    Done,
    Refused,
    Timeout,
}

pub fn start_connect(
    id: usize,
    ip: [u8; 4],
    port: u16,
    timeout_ms: u32,
) -> Result<(), &'static str> {
    if id >= MAX_SOCKS || port == 0 {
        return Err("bad address");
    }
    let (used, kind, state) = {
        let s = &socks()[id];
        (s.used, s.kind, s.state)
    };
    if !used || kind != SockKind::Tcp {
        return Err("not a tcp socket");
    }
    if state != TcpState::Closed {
        return Err("already connected");
    }
    let local_port = {
        let p = socks()[id].local_port;
        if p != 0 {
            p
        } else {
            alloc_ephemeral()
        }
    };
    let bound_ip = socks()[id].local_ip;
    let local_ip = if bound_ip != [0; 4] {
        bound_ip
    } else if ip[0] == 127 {
        [127, 0, 0, 1]
    } else {
        net::our_ip()
    };
    let local = net::is_local_ip(ip);
    if !local {
        if !net::is_initialized() {
            return Err("no network interface");
        }
        if net::our_ip() == [0; 4] {
            return Err("no IP address");
        }
    }
    let iss = new_iss(id);
    let now = pit::ticks();
    {
        let s = &mut socks()[id];
        s.local_port = local_port;
        s.local_ip = local_ip;
        s.remote_ip = ip;
        s.remote_port = port;
        s.connected = true;
        s.state = TcpState::SynSent;
        s.snd_una = iss;
        s.snd_nxt = iss.wrapping_add(1);
        s.syn_seq = iss;
        s.rcv_nxt = 0;
        s.rst = false;
        s.peer_closed = false;
        s.start_tick = now;
        s.timeout_ticks = ((timeout_ms + 9) / 10).max(30);
        s.last_tx_tick = now;
        s.tx_attempts = 1;
    }
    if !sock_send(id, 0x02, iss, 0, &[]) {
        let s = &mut socks()[id];
        if s.used {
            s.state = TcpState::Closed;
        }
        return Err("ARP/send failed");
    }
    Ok(())
}

pub fn connect_progress(id: usize) -> ConnectResult {
    if id >= MAX_SOCKS {
        return ConnectResult::Refused;
    }
    let (used, state, rst, start, timeout, last, attempts, iss) = {
        let s = &socks()[id];
        (
            s.used,
            s.state,
            s.rst,
            s.start_tick,
            s.timeout_ticks,
            s.last_tx_tick,
            s.tx_attempts,
            s.syn_seq,
        )
    };
    if !used {
        return ConnectResult::Refused;
    }
    if state == TcpState::Established {
        return ConnectResult::Done;
    }
    if rst || state == TcpState::Closed {
        return ConnectResult::Refused;
    }
    if state != TcpState::SynSent {
        return ConnectResult::Refused;
    }
    let now = pit::ticks();
    if now.wrapping_sub(start) >= timeout {
        let s = &mut socks()[id];
        if s.used {
            s.state = TcpState::Closed;
        }
        return ConnectResult::Timeout;
    }
    if now.wrapping_sub(last) >= SYN_RETRY_TICKS && attempts < 6 {
        {
            let s = &mut socks()[id];
            if s.used {
                s.last_tx_tick = now;
                s.tx_attempts = attempts + 1;
            }
        }
        let _ = sock_send(id, 0x02, iss, 0, &[]);
    }
    ConnectResult::Pending
}

pub enum SendProgress {
    Pending,
    Done,
    Reset,
    Timeout,
}

pub fn send_begin(id: usize, chunk: &[u8]) -> Result<(), &'static str> {
    if id >= MAX_SOCKS || chunk.is_empty() || chunk.len() > TX_CAP {
        return Err("bad send");
    }
    let (used, kind, state, active, seq, ack) = {
        let s = &socks()[id];
        (
            s.used,
            s.kind,
            s.state,
            s.tx_active,
            s.snd_nxt,
            s.rcv_nxt,
        )
    };
    if !used || kind != SockKind::Tcp || state != TcpState::Established {
        return Err("not connected");
    }
    if active {
        return Err("send busy");
    }
    let len = chunk.len();
    let target = seq.wrapping_add(len as u32);
    let now = pit::ticks();
    {
        let s = &mut socks()[id];
        s.tx_buf[..len].copy_from_slice(chunk);
        s.tx_len = len as u16;
        s.tx_active = true;
        s.tx_target = target;
        s.tx_last_tick = now;
        s.tx_attempts = 1;
        s.snd_nxt = target;
    }
    if !sock_send(id, 0x18, seq, ack, chunk) {
        let s = &mut socks()[id];
        if s.used {
            s.tx_active = false;
            s.snd_nxt = seq;
        }
        return Err("send failed");
    }
    Ok(())
}

pub fn send_progress(id: usize) -> SendProgress {
    if id >= MAX_SOCKS {
        return SendProgress::Reset;
    }
    let (used, rst, active, snd_una, target, last, attempts) = {
        let s = &socks()[id];
        (
            s.used,
            s.rst,
            s.tx_active,
            s.snd_una,
            s.tx_target,
            s.tx_last_tick,
            s.tx_attempts,
        )
    };
    if !used || rst {
        return SendProgress::Reset;
    }
    if !active {
        return SendProgress::Done;
    }
    if snd_una.wrapping_sub(target) < 0x8000_0000 {
        socks()[id].tx_active = false;
        return SendProgress::Done;
    }
    let now = pit::ticks();
    if now.wrapping_sub(last) >= SEND_RETRY_TICKS {
        if attempts >= 2 {
            socks()[id].tx_active = false;
            return SendProgress::Timeout;
        }
        let (ack, len) = {
            let s = &socks()[id];
            (s.rcv_nxt, s.tx_len as usize)
        };
        let mut tmp = [0u8; TX_CAP];
        {
            let s = &socks()[id];
            tmp[..len].copy_from_slice(&s.tx_buf[..len]);
        }
        let seq = target.wrapping_sub(len as u32);
        let ok = sock_send(id, 0x18, seq, ack, &tmp[..len]);
        let s = &mut socks()[id];
        if !s.used {
            return SendProgress::Reset;
        }
        if !ok {
            s.tx_active = false;
            return SendProgress::Timeout;
        }
        s.tx_last_tick = now;
        s.tx_attempts = attempts + 1;
    }
    SendProgress::Pending
}

pub enum RecvResult {
    Data(usize),
    Eof,
    Pending,
    Error,
}

pub fn recv_try(id: usize, out: &mut [u8]) -> RecvResult {
    if id >= MAX_SOCKS {
        return RecvResult::Error;
    }
    let (used, kind, state, rx_len, peer_closed, rst) = {
        let s = &socks()[id];
        (
            s.used,
            s.kind,
            s.state,
            s.rx_len as usize,
            s.peer_closed,
            s.rst,
        )
    };
    if !used || kind != SockKind::Tcp {
        return RecvResult::Error;
    }
    if state == TcpState::Listen
        || state == TcpState::SynSent
        || state == TcpState::SynRecv
    {
        return RecvResult::Error;
    }
    if rx_len > 0 {
        let n = out.len().min(rx_len);
        let s = &mut socks()[id];
        let head = s.rx_head as usize;
        for i in 0..n {
            out[i] = s.rx_buf[(head + i) % RX_CAP];
        }
        s.rx_head = ((head + n) % RX_CAP) as u16;
        s.rx_len -= n as u16;
        return RecvResult::Data(n);
    }
    if peer_closed || rst || state == TcpState::Closed || state == TcpState::TimeWait {
        return RecvResult::Eof;
    }
    if matches!(
        state,
        TcpState::Established | TcpState::FinWait1 | TcpState::FinWait2 | TcpState::CloseWait
    ) {
        return RecvResult::Pending;
    }
    RecvResult::Error
}

pub fn shutdown(id: usize, how: u32) -> i32 {
    if id >= MAX_SOCKS {
        return -1;
    }
    let (used, kind, state) = {
        let s = &socks()[id];
        (s.used, s.kind, s.state)
    };
    if !used || kind != SockKind::Tcp {
        return -1;
    }
    if how == 0 {
        return 0;
    }
    if state == TcpState::Established || state == TcpState::CloseWait {
        let (local_ip, local_port, remote_ip, remote_port, snd_nxt, rcv_nxt) = {
            let s = &socks()[id];
            (
                s.local_ip,
                s.local_port,
                s.remote_ip,
                s.remote_port,
                s.snd_nxt,
                s.rcv_nxt,
            )
        };
        let src = if local_ip == [0; 4] {
            net::our_ip()
        } else {
            local_ip
        };
        let _ = send_seg(
            src,
            remote_ip,
            local_port,
            remote_port,
            snd_nxt,
            rcv_nxt,
            0x11,
            RX_CAP as u16,
            &[],
        );
        let s = &mut socks()[id];
        if s.used {
            s.snd_nxt = snd_nxt.wrapping_add(1);
            s.state = if state == TcpState::CloseWait {
                TcpState::LastAck
            } else {
                TcpState::FinWait1
            };
            s.close_tick = pit::ticks();
        }
    }
    0
}

// --- bind / listen ---

pub fn bind(id: usize, addr: Addr) -> i32 {
    if id >= MAX_SOCKS {
        return -1;
    }
    let (used, kind, state, bound) = {
        let s = &socks()[id];
        (s.used, s.kind, s.state, s.local_port)
    };
    if !used || bound != 0 {
        return -1;
    }
    if kind == SockKind::Tcp && state != TcpState::Closed {
        return -1;
    }
    let port = if addr.port == 0 {
        alloc_ephemeral()
    } else {
        addr.port
    };
    if kind == SockKind::Tcp {
        if tcp_port_busy(port, id) {
            return -1;
        }
    } else if kind == SockKind::Udp {
        if udp_port_busy(port, id) {
            return -1;
        }
    } else {
        return -1;
    }
    let s = &mut socks()[id];
    s.local_ip = addr.ip;
    s.local_port = port;
    0
}

pub fn listen(id: usize, backlog: i32) -> i32 {
    if id >= MAX_SOCKS {
        return -1;
    }
    let (used, kind, state, port) = {
        let s = &socks()[id];
        (s.used, s.kind, s.state, s.local_port)
    };
    if !used || kind != SockKind::Tcp || state != TcpState::Closed || port == 0 {
        return -1;
    }
    let bl = backlog.clamp(1, ACCEPT_Q as i32) as u8;
    let s = &mut socks()[id];
    s.state = TcpState::Listen;
    s.backlog = bl;
    s.accept_len = 0;
    for q in s.accept_q.iter_mut() {
        *q = -1;
    }
    0
}

// --- UDP ---

pub fn udp_bind(id: usize, addr: Addr) -> i32 {
    if id >= MAX_SOCKS {
        return -1;
    }
    let (used, kind, bound) = {
        let s = &socks()[id];
        (s.used, s.kind, s.local_port)
    };
    if !used || kind != SockKind::Udp || bound != 0 {
        return -1;
    }
    let port = if addr.port == 0 {
        alloc_ephemeral()
    } else {
        addr.port
    };
    if udp_port_busy(port, id) {
        return -1;
    }
    let s = &mut socks()[id];
    s.local_ip = addr.ip;
    s.local_port = port;
    0
}

pub fn udp_connect(id: usize, addr: Addr) -> i32 {
    if id >= MAX_SOCKS {
        return -1;
    }
    let (used, kind, bound) = {
        let s = &socks()[id];
        (s.used, s.kind, s.local_port)
    };
    if !used || kind != SockKind::Udp || addr.port == 0 {
        return -1;
    }
    if bound == 0 {
        let p = alloc_ephemeral();
        socks()[id].local_port = p;
    }
    let s = &mut socks()[id];
    s.remote_ip = addr.ip;
    s.remote_port = addr.port;
    s.connected = true;
    0
}

pub fn udp_send(id: usize, dst_ip: [u8; 4], dst_port: u16, data: &[u8]) -> i32 {
    if id >= MAX_SOCKS || data.len() > 1472 || dst_port == 0 {
        return -1;
    }
    let (used, kind, bound, local_ip) = {
        let s = &socks()[id];
        (s.used, s.kind, s.local_port, s.local_ip)
    };
    if !used || kind != SockKind::Udp {
        return -1;
    }
    let port = if bound != 0 {
        bound
    } else {
        let p = alloc_ephemeral();
        socks()[id].local_port = p;
        p
    };
    let src_ip = if local_ip != [0; 4] {
        local_ip
    } else if dst_ip[0] == 127 {
        [127, 0, 0, 1]
    } else {
        net::our_ip()
    };
    if net::udp_send_socket(src_ip, port, dst_ip, dst_port, data) {
        unsafe {
            UDP_TX_DGRAMS = UDP_TX_DGRAMS.wrapping_add(1);
        }
        data.len() as i32
    } else {
        -1
    }
}

pub fn udp_send_connected(id: usize, data: &[u8]) -> i32 {
    if id >= MAX_SOCKS {
        return -1;
    }
    let (used, kind, connected, rip, rport) = {
        let s = &socks()[id];
        (
            s.used,
            s.kind,
            s.connected,
            s.remote_ip,
            s.remote_port,
        )
    };
    if !used || kind != SockKind::Udp || !connected {
        return -1;
    }
    udp_send(id, rip, rport, data)
}

pub enum DgramResult {
    Data(usize, [u8; 4], u16),
    Pending,
    Error,
}

pub fn udp_recv_try(id: usize, out: &mut [u8]) -> DgramResult {
    if id >= MAX_SOCKS {
        return DgramResult::Error;
    }
    let (used, kind, count) = {
        let s = &socks()[id];
        (s.used, s.kind, s.dg_count as usize)
    };
    if !used || kind != SockKind::Udp {
        return DgramResult::Error;
    }
    if count == 0 {
        return DgramResult::Pending;
    }
    let (n, src_ip, src_port) = {
        let s = &mut socks()[id];
        let dlen = s.dg_len[0] as usize;
        let n = out.len().min(dlen);
        for i in 0..n {
            out[i] = s.dg_buf[0][i];
        }
        let src_ip = s.dg_src_ip[0];
        let src_port = s.dg_src_port[0];
        let cnt = s.dg_count as usize;
        for i in 1..cnt {
            s.dg_len[i - 1] = s.dg_len[i];
            s.dg_src_ip[i - 1] = s.dg_src_ip[i];
            s.dg_src_port[i - 1] = s.dg_src_port[i];
            s.dg_buf[i - 1] = s.dg_buf[i];
        }
        s.dg_count -= 1;
        (n, src_ip, src_port)
    };
    DgramResult::Data(n, src_ip, src_port)
}

/// Диспетчер входящих UDP-датаграмм для пользовательских сокетов.
/// Возвращает true, если датаграмму забрал сокет.
pub fn on_udp(
    src_ip: [u8; 4],
    src_port: u16,
    dst_ip: [u8; 4],
    dst_port: u16,
    data: &[u8],
) -> bool {
    let tbl = socks();
    let mut matched: i16 = -1;
    for i in 0..MAX_SOCKS {
        let s = &tbl[i];
        if !s.used || s.kind != SockKind::Udp {
            continue;
        }
        if s.local_port != dst_port {
            continue;
        }
        if s.local_ip != [0; 4] && s.local_ip != dst_ip {
            continue;
        }
        if s.connected && (s.remote_ip != src_ip || s.remote_port != src_port) {
            continue;
        }
        matched = i as i16;
        break;
    }
    if matched < 0 {
        return false;
    }
    let id = matched as usize;
    let s = &mut socks()[id];
    if (s.dg_count as usize) < UDP_DG {
        let idx = s.dg_count as usize;
        let n = data.len().min(UDP_DG_CAP);
        s.dg_buf[idx][..n].copy_from_slice(&data[..n]);
        s.dg_len[idx] = n as u16;
        s.dg_src_ip[idx] = src_ip;
        s.dg_src_port[idx] = src_port;
        s.dg_count += 1;
        unsafe {
            UDP_RX_DGRAMS = UDP_RX_DGRAMS.wrapping_add(1);
        }
    }
    true
}

// --- статистика для netstat ---

#[derive(Clone, Copy)]
pub struct SockStats {
    pub tcp_rx_segs: u32,
    pub tcp_tx_segs: u32,
    pub tcp_rx_bytes: u32,
    pub tcp_tx_bytes: u32,
    pub tcp_active: u32,
    pub tcp_listeners: u32,
    pub udp_socks: u32,
    pub udp_rx_dgrams: u32,
    pub udp_tx_dgrams: u32,
}

pub fn stats() -> SockStats {
    let mut tcp_active = 0u32;
    let mut tcp_listeners = 0u32;
    let mut udp_socks = 0u32;
    let tbl = socks();
    for s in tbl.iter() {
        if !s.used {
            continue;
        }
        match s.kind {
            SockKind::Tcp => {
                if s.state == TcpState::Listen {
                    tcp_listeners += 1;
                } else if s.state != TcpState::Closed {
                    tcp_active += 1;
                }
            }
            SockKind::Udp => udp_socks += 1,
            SockKind::None => {}
        }
    }
    unsafe {
        SockStats {
            tcp_rx_segs: TCP_RX_SEGS,
            tcp_tx_segs: TCP_TX_SEGS,
            tcp_rx_bytes: TCP_RX_BYTES,
            tcp_tx_bytes: TCP_TX_BYTES,
            tcp_active,
            tcp_listeners,
            udp_socks,
            udp_rx_dgrams: UDP_RX_DGRAMS,
            udp_tx_dgrams: UDP_TX_DGRAMS,
        }
    }
}
