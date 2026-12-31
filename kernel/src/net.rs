// Минимальный сетевой стек: Ethernet, ARP, IPv4, ICMP echo (ping).
// Адресация статическая: 10.0.2.15/24, шлюз 10.0.2.2 (сеть QEMU user-mode).

use crate::e1000;
use crate::pci::PciDevice;

static mut CFG_IP: [u8; 4] = [10, 0, 2, 15];
static mut CFG_MASK: [u8; 4] = [255, 255, 255, 0];
static mut CFG_GW: [u8; 4] = [10, 0, 2, 2];
static mut CFG_DNS: [u8; 4] = [10, 0, 2, 3];

pub fn our_ip() -> [u8; 4] {
    unsafe { *core::ptr::addr_of!(CFG_IP) }
}
pub fn netmask() -> [u8; 4] {
    unsafe { *core::ptr::addr_of!(CFG_MASK) }
}
pub fn gateway() -> [u8; 4] {
    unsafe { *core::ptr::addr_of!(CFG_GW) }
}
pub fn dns_server() -> [u8; 4] {
    unsafe { *core::ptr::addr_of!(CFG_DNS) }
}
pub fn set_dns_server(ip: [u8; 4]) {
    unsafe {
        *core::ptr::addr_of_mut!(CFG_DNS) = ip;
    }
}
pub fn set_ip_config(ip: [u8; 4], mask: [u8; 4], gw: [u8; 4], dns: [u8; 4]) {
    unsafe {
        *core::ptr::addr_of_mut!(CFG_IP) = ip;
        *core::ptr::addr_of_mut!(CFG_MASK) = mask;
        *core::ptr::addr_of_mut!(CFG_GW) = gw;
        *core::ptr::addr_of_mut!(CFG_DNS) = dns;
    }
}

const ETHERTYPE_IPV4: u16 = 0x0800;
const ETHERTYPE_ARP: u16 = 0x0806;
const IP_PROTO_ICMP: u8 = 1;
const IP_PROTO_TCP: u8 = 6;
const IP_PROTO_UDP: u8 = 17;
const UDP_CMD_PORT: u16 = 4444;
const ARP_TABLE_SIZE: usize = 16;
const FRAME_BUF_SIZE: usize = 2048;
const PING_ID: u16 = 0x4B4F;

#[derive(Clone, Copy)]
pub struct ArpEntry {
    pub ip: [u8; 4],
    pub mac: [u8; 6],
    pub valid: bool,
}

static mut ARP_TABLE: [ArpEntry; ARP_TABLE_SIZE] = [ArpEntry {
    ip: [0; 4],
    mac: [0; 6],
    valid: false,
}; ARP_TABLE_SIZE];
static mut ARP_NEXT: usize = 0;

static mut INITIALIZED: bool = false;
static mut RX_FRAME: [u8; FRAME_BUF_SIZE] = [0; FRAME_BUF_SIZE];
static mut TX_FRAME: [u8; 1514] = [0; 1514];
static mut IP_TX_BUF: [u8; 1500] = [0; 1500];
static mut ICMP_REPLY_BUF: [u8; 1500] = [0; 1500];
static mut IP_ID: u16 = 1;

static mut RX_FRAMES: u32 = 0;
static mut TX_FRAMES: u32 = 0;
static mut ARP_RX_REQUESTS: u32 = 0;
static mut ARP_RX_REPLIES: u32 = 0;
static mut ARP_TX_REQUESTS: u32 = 0;
static mut ARP_TX_REPLIES: u32 = 0;
static mut IP_RX: u32 = 0;
static mut IP_TX: u32 = 0;
static mut IP_DROPPED: u32 = 0;
static mut ICMP_RX_REQUESTS: u32 = 0;
static mut ICMP_RX_REPLIES: u32 = 0;
static mut ICMP_TX_REQUESTS: u32 = 0;
static mut ICMP_TX_REPLIES: u32 = 0;
static mut UDP_RX: u32 = 0;
static mut UDP_TX: u32 = 0;
static mut UDP_REPLY_LEN: usize = 0;
static mut UDP_REPLY_GOT: bool = false;
static mut UDP_REPLY_BUF: [u8; 1472] = [0; 1472];

static mut PING_WAIT: bool = false;
static mut PING_GOT: bool = false;
static mut PING_SEQ: u16 = 0;
static mut PING_TTL: u8 = 0;
static mut PING_BYTES: usize = 0;
static mut PING_START_MS: u32 = 0;
static mut PING_TIME_MS: u32 = 0;

// --- loopback: пакеты к 127.0.0.1 и собственному IP кладём в очередь и
// разбираем в net::poll(), не трогая e1000 и ARP. ---
const LOOP_CAP: usize = 8;
const LOOP_DATA: usize = 1500;

#[derive(Clone, Copy)]
struct LoopPkt {
    used: bool,
    src: [u8; 4],
    dst: [u8; 4],
    proto: u8,
    len: u16,
    data: [u8; LOOP_DATA],
}

const EMPTY_LOOP: LoopPkt = LoopPkt {
    used: false,
    src: [0; 4],
    dst: [0; 4],
    proto: 0,
    len: 0,
    data: [0; LOOP_DATA],
};

static mut LOOP_Q: [LoopPkt; LOOP_CAP] = [EMPTY_LOOP; LOOP_CAP];
static mut LOOP_HEAD: usize = 0;
static mut LOOP_LEN: usize = 0;
static mut LOOP_SCRATCH: [u8; LOOP_DATA] = [0; LOOP_DATA];
static mut LOOP_TX: u32 = 0;
static mut LOOP_RX: u32 = 0;

/// Локальный ли адрес: 127.0.0.0/8 или собственный IP интерфейса.
pub fn is_local_ip(ip: [u8; 4]) -> bool {
    ip == our_ip() || ip[0] == 127
}

/// Счётчики loopback-пакетов (rx/tx) для netstat.
pub fn loopback_stats() -> (u32, u32) {
    unsafe {
        (
            *core::ptr::addr_of!(LOOP_RX),
            *core::ptr::addr_of!(LOOP_TX),
        )
    }
}

fn push_loopback(src: [u8; 4], dst: [u8; 4], proto: u8, payload: &[u8]) -> bool {
    if payload.len() > LOOP_DATA {
        return false;
    }
    unsafe {
        let len = *core::ptr::addr_of!(LOOP_LEN);
        if len >= LOOP_CAP {
            return false;
        }
        let head = *core::ptr::addr_of!(LOOP_HEAD);
        let idx = (head + len) % LOOP_CAP;
        let q = &mut *core::ptr::addr_of_mut!(LOOP_Q);
        let p = &mut q[idx];
        p.used = true;
        p.src = src;
        p.dst = dst;
        p.proto = proto;
        p.len = payload.len() as u16;
        p.data[..payload.len()].copy_from_slice(payload);
        *core::ptr::addr_of_mut!(LOOP_LEN) = len + 1;
        LOOP_TX = LOOP_TX.wrapping_add(1);
    }
    true
}

fn drain_loopback() {
    for _ in 0..64 {
        let len = unsafe { *core::ptr::addr_of!(LOOP_LEN) };
        if len == 0 {
            return;
        }
        let (src, dst, proto, plen) = unsafe {
            let q = &mut *core::ptr::addr_of_mut!(LOOP_Q);
            let head = *core::ptr::addr_of!(LOOP_HEAD);
            let p = &mut q[head];
            let plen = p.len as usize;
            let scratch = &mut *core::ptr::addr_of_mut!(LOOP_SCRATCH);
            scratch[..plen].copy_from_slice(&p.data[..plen]);
            let info = (p.src, p.dst, p.proto, plen);
            p.used = false;
            *core::ptr::addr_of_mut!(LOOP_HEAD) = (head + 1) % LOOP_CAP;
            *core::ptr::addr_of_mut!(LOOP_LEN) = len - 1;
            LOOP_RX = LOOP_RX.wrapping_add(1);
            info
        };
        let scratch = unsafe { &*core::ptr::addr_of!(LOOP_SCRATCH) };
        deliver_local(src, dst, proto, &scratch[..plen]);
    }
}

fn deliver_local(src: [u8; 4], dst: [u8; 4], proto: u8, payload: &[u8]) {
    match proto {
        IP_PROTO_UDP => handle_udp(src, dst, payload),
        IP_PROTO_TCP => crate::socket::on_tcp(src, dst, payload),
        _ => {}
    }
}

#[inline]
fn be16(data: &[u8], off: usize) -> u16 {
    ((data[off] as u16) << 8) | data[off + 1] as u16
}

#[inline]
fn put_be16(data: &mut [u8], off: usize, value: u16) {
    data[off] = (value >> 8) as u8;
    data[off + 1] = value as u8;
}

/// Контрольная сумма Internet checksum (RFC 1071).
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

/// Инициализирует драйвер e1000 и сетевой стек.
pub fn init() -> bool {
    if !e1000::init() {
        return false;
    }
    unsafe {
        INITIALIZED = true;
    }
    // DHCP-клиент при загрузке: если сервер не ответил, остаётся статический адрес.
    match crate::dhcp::run(3000) {
        Ok(l) => {
            crate::kprintln!(
                "net: dhcp bound {}.{}.{}.{} mask {}.{}.{}.{} gw {}.{}.{}.{} dns {}.{}.{}.{} lease {}s",
                l.ip[0], l.ip[1], l.ip[2], l.ip[3],
                l.mask[0], l.mask[1], l.mask[2], l.mask[3],
                l.gw[0], l.gw[1], l.gw[2], l.gw[3],
                l.dns[0], l.dns[1], l.dns[2], l.dns[3],
                l.lease_secs
            );
        }
        Err(e) => {
            let ip = our_ip();
            let gw = gateway();
            crate::kprintln!(
                "net: dhcp failed ({}), using static {}.{}.{}.{} gw {}.{}.{}.{}",
                e,
                ip[0], ip[1], ip[2], ip[3],
                gw[0], gw[1], gw[2], gw[3]
            );
        }
    }
    true
}

pub fn is_initialized() -> bool {
    unsafe { *core::ptr::addr_of!(INITIALIZED) }
}

pub fn mac() -> [u8; 6] {
    e1000::mac()
}

pub fn link_up() -> bool {
    e1000::link_up()
}

pub fn pci_info() -> Option<PciDevice> {
    e1000::pci_info()
}

pub fn driver_name() -> &'static str {
    "e1000"
}

pub fn arp_entries() -> &'static [ArpEntry] {
    unsafe { &*core::ptr::addr_of!(ARP_TABLE) }
}

pub fn arp_clear() {
    unsafe {
        let table = &mut *core::ptr::addr_of_mut!(ARP_TABLE);
        for e in table.iter_mut() {
            e.valid = false;
        }
        ARP_NEXT = 0;
    }
}

fn arp_lookup(ip: [u8; 4]) -> Option<[u8; 6]> {
    unsafe {
        let table = &*core::ptr::addr_of!(ARP_TABLE);
        for e in table.iter() {
            if e.valid && e.ip == ip {
                return Some(e.mac);
            }
        }
    }
    None
}

fn arp_insert(ip: [u8; 4], mac: [u8; 6]) {
    if ip == [0, 0, 0, 0] || mac == [0; 6] || mac == [0xFF; 6] {
        return;
    }
    unsafe {
        let table = &mut *core::ptr::addr_of_mut!(ARP_TABLE);
        for e in table.iter_mut() {
            if e.valid && e.ip == ip {
                e.mac = mac;
                return;
            }
        }
        for e in table.iter_mut() {
            if !e.valid {
                e.ip = ip;
                e.mac = mac;
                e.valid = true;
                return;
            }
        }
        let idx = ARP_NEXT % ARP_TABLE_SIZE;
        table[idx] = ArpEntry {
            ip,
            mac,
            valid: true,
        };
        ARP_NEXT = (idx + 1) % ARP_TABLE_SIZE;
    }
}

/// Разбирает IPv4-адрес вида "10.0.2.2".
pub fn parse_ipv4(s: &str) -> Option<[u8; 4]> {
    let mut parts = s.split('.');
    let mut ip = [0u8; 4];
    for slot in ip.iter_mut() {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 {
            return None;
        }
        let mut value: u16 = 0;
        for b in part.bytes() {
            if !b.is_ascii_digit() {
                return None;
            }
            value = value * 10 + (b - b'0') as u16;
        }
        if value > 255 {
            return None;
        }
        *slot = value as u8;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(ip)
}

/// Опрашивает loopback-очередь и кольцо приёма e1000, обрабатывает все
/// пришедшие кадры, затем убирает закрытые осиротевшие сокеты.
pub fn poll() {
    drain_loopback();
    if is_initialized() {
        unsafe {
            let buf = &mut *core::ptr::addr_of_mut!(RX_FRAME);
            loop {
                let len = match e1000::recv_frame(buf) {
                    Some(n) => n,
                    None => break,
                };
                handle_frame(&buf[..len]);
            }
        }
    }
    drain_loopback();
    crate::socket::reap();
}

fn handle_frame(frame: &[u8]) {
    if frame.len() < 14 {
        return;
    }
    let dst = [frame[0], frame[1], frame[2], frame[3], frame[4], frame[5]];
    let src = [frame[6], frame[7], frame[8], frame[9], frame[10], frame[11]];
    let ethertype = be16(frame, 12);
    let our_mac = e1000::mac();
    let broadcast = dst == [0xFF; 6];
    if dst != our_mac && !broadcast {
        return;
    }
    unsafe {
        RX_FRAMES = RX_FRAMES.wrapping_add(1);
    }
    let payload = &frame[14..];
    match ethertype {
        ETHERTYPE_ARP => handle_arp(payload),
        ETHERTYPE_IPV4 => handle_ipv4(src, payload),
        _ => {}
    }
}

fn handle_arp(pkt: &[u8]) {
    if pkt.len() < 28 {
        return;
    }
    let htype = be16(pkt, 0);
    let ptype = be16(pkt, 2);
    let hlen = pkt[4];
    let plen = pkt[5];
    let oper = be16(pkt, 6);
    if htype != 1 || ptype != ETHERTYPE_IPV4 || hlen != 6 || plen != 4 {
        return;
    }
    let sha = [pkt[8], pkt[9], pkt[10], pkt[11], pkt[12], pkt[13]];
    let spa = [pkt[14], pkt[15], pkt[16], pkt[17]];
    let tpa = [pkt[24], pkt[25], pkt[26], pkt[27]];
    if spa != [0, 0, 0, 0] {
        arp_insert(spa, sha);
    }
    if oper == 1 {
        unsafe {
            ARP_RX_REQUESTS = ARP_RX_REQUESTS.wrapping_add(1);
        }
        if tpa == our_ip() {
            send_arp_reply(sha, spa);
        }
    } else if oper == 2 {
        unsafe {
            ARP_RX_REPLIES = ARP_RX_REPLIES.wrapping_add(1);
        }
    }
}

fn send_arp_request(target_ip: [u8; 4]) {
    let mut pkt = [0u8; 28];
    put_be16(&mut pkt, 0, 1);
    put_be16(&mut pkt, 2, ETHERTYPE_IPV4);
    pkt[4] = 6;
    pkt[5] = 4;
    put_be16(&mut pkt, 6, 1);
    let mac = e1000::mac();
    pkt[8..14].copy_from_slice(&mac);
    pkt[14..18].copy_from_slice(&our_ip());
    pkt[24..28].copy_from_slice(&target_ip);
    if send_eth([0xFF; 6], ETHERTYPE_ARP, &pkt) {
        unsafe {
            ARP_TX_REQUESTS = ARP_TX_REQUESTS.wrapping_add(1);
        }
    }
}

fn send_arp_reply(dst_mac: [u8; 6], dst_ip: [u8; 4]) {
    let mut pkt = [0u8; 28];
    put_be16(&mut pkt, 0, 1);
    put_be16(&mut pkt, 2, ETHERTYPE_IPV4);
    pkt[4] = 6;
    pkt[5] = 4;
    put_be16(&mut pkt, 6, 2);
    let mac = e1000::mac();
    pkt[8..14].copy_from_slice(&mac);
    pkt[14..18].copy_from_slice(&our_ip());
    pkt[18..24].copy_from_slice(&dst_mac);
    pkt[24..28].copy_from_slice(&dst_ip);
    if send_eth(dst_mac, ETHERTYPE_ARP, &pkt) {
        unsafe {
            ARP_TX_REPLIES = ARP_TX_REPLIES.wrapping_add(1);
        }
    }
}

fn send_eth(dst: [u8; 6], ethertype: u16, payload: &[u8]) -> bool {
    let len = 14 + payload.len();
    if len > 1514 {
        return false;
    }
    unsafe {
        let frame = &mut *core::ptr::addr_of_mut!(TX_FRAME);
        frame[0..6].copy_from_slice(&dst);
        frame[6..12].copy_from_slice(&e1000::mac());
        put_be16(frame, 12, ethertype);
        frame[14..14 + payload.len()].copy_from_slice(payload);
        let send_len = if len < 60 { 60 } else { len };
        for b in &mut frame[len..send_len] {
            *b = 0;
        }
        if e1000::send_frame(&frame[..send_len]) {
            TX_FRAMES = TX_FRAMES.wrapping_add(1);
            true
        } else {
            false
        }
    }
}

fn handle_ipv4(eth_src: [u8; 6], pkt: &[u8]) {
    if pkt.len() < 20 {
        return;
    }
    let ver_ihl = pkt[0];
    if ver_ihl >> 4 != 4 {
        return;
    }
    let ihl = ((ver_ihl & 0x0F) as usize) * 4;
    if ihl < 20 || pkt.len() < ihl {
        return;
    }
    let total_len = be16(pkt, 2) as usize;
    if total_len < ihl || total_len > pkt.len() {
        return;
    }
    if checksum(&pkt[..ihl]) != 0 {
        unsafe {
            IP_DROPPED = IP_DROPPED.wrapping_add(1);
        }
        return;
    }
    let ttl = pkt[8];
    let proto = pkt[9];
    let src = [pkt[12], pkt[13], pkt[14], pkt[15]];
    let dst = [pkt[16], pkt[17], pkt[18], pkt[19]];
    unsafe {
        IP_RX = IP_RX.wrapping_add(1);
    }
    let payload = &pkt[ihl..total_len];
    let dhcp_udp = proto == IP_PROTO_UDP
        && payload.len() >= 8
        && (be16(payload, 2) == 68 || be16(payload, 2) == 67);
    let for_us = dst == our_ip()
        || dst == [255, 255, 255, 255]
        || dst == [0, 0, 0, 0]
        || dst[0] == 127
        || dhcp_udp;
    if !for_us {
        return;
    }
    match proto {
        IP_PROTO_ICMP => handle_icmp(eth_src, src, ttl, payload),
        IP_PROTO_UDP => handle_udp(src, dst, payload),
        IP_PROTO_TCP => crate::socket::on_tcp(src, dst, payload),
        _ => {}
    }
}

fn handle_udp(src_ip: [u8; 4], dst_ip: [u8; 4], pkt: &[u8]) {
    if pkt.len() < 8 {
        return;
    }
    let src_port = be16(pkt, 0);
    let dst_port = be16(pkt, 2);
    let ulen = be16(pkt, 4) as usize;
    if ulen < 8 || ulen > pkt.len() {
        return;
    }
    let udp = &pkt[..ulen];
    if be16(udp, 6) != 0 && udp_checksum(src_ip, dst_ip, udp) != 0 {
        return;
    }
    unsafe {
        UDP_RX = UDP_RX.wrapping_add(1);
    }
    let data = &udp[8..ulen];
    if dst_port == 68 {
        crate::dhcp::on_udp(src_ip, data);
    } else if dst_port == crate::dns::DNS_PORT {
        crate::dns::on_udp(data);
    } else if crate::socket::on_udp(src_ip, src_port, dst_ip, dst_port, data) {
        // датаграмму забрал пользовательский сокет
    } else if dst_port == UDP_CMD_PORT {
        unsafe {
            let buf = &mut *core::ptr::addr_of_mut!(UDP_REPLY_BUF);
            let n = data.len().min(buf.len());
            buf[..n].copy_from_slice(&data[..n]);
            *core::ptr::addr_of_mut!(UDP_REPLY_LEN) = n;
            *core::ptr::addr_of_mut!(UDP_REPLY_GOT) = true;
        }
    }
}

fn udp_checksum(src_ip: [u8; 4], dst_ip: [u8; 4], udp: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    sum += ((src_ip[0] as u32) << 8) | src_ip[1] as u32;
    sum += ((src_ip[2] as u32) << 8) | src_ip[3] as u32;
    sum += ((dst_ip[0] as u32) << 8) | dst_ip[1] as u32;
    sum += ((dst_ip[2] as u32) << 8) | dst_ip[3] as u32;
    sum += 17u32;
    sum += udp.len() as u32;
    let mut i = 0usize;
    while i + 1 < udp.len() {
        sum += ((udp[i] as u32) << 8) | udp[i + 1] as u32;
        i += 2;
    }
    if i < udp.len() {
        sum += (udp[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn build_udp(src_ip: [u8; 4], src_port: u16, dst_ip: [u8; 4], dst_port: u16, data: &[u8]) -> Option<([u8; 1500], usize)> {
    let total = 8 + data.len();
    if total > 1500 {
        return None;
    }
    let mut pkt = [0u8; 1500];
    put_be16(&mut pkt, 0, src_port);
    put_be16(&mut pkt, 2, dst_port);
    put_be16(&mut pkt, 4, total as u16);
    pkt[8..8 + data.len()].copy_from_slice(data);
    let csum = udp_checksum(src_ip, dst_ip, &pkt[..total]);
    let csum = if csum == 0 { 0xFFFF } else { csum };
    put_be16(&mut pkt, 6, csum);
    Some((pkt, total))
}

/// Отправляет UDP-датаграмму от our_ip через маршрутизацию/ARP.
pub fn udp_send(src_port: u16, dst_ip: [u8; 4], dst_port: u16, data: &[u8]) -> bool {
    if !is_initialized() {
        return false;
    }
    let src_ip = our_ip();
    let (pkt, total) = match build_udp(src_ip, src_port, dst_ip, dst_port, data) {
        Some(v) => v,
        None => return false,
    };
    if send_ip_segment(dst_ip, IP_PROTO_UDP, &pkt[..total]) {
        unsafe {
            UDP_TX = UDP_TX.wrapping_add(1);
        }
        true
    } else {
        false
    }
}

/// Отправляет UDP с произвольного адреса (для DHCP: 0.0.0.0 -> broadcast).
pub fn udp_send_raw(
    src_ip: [u8; 4],
    src_port: u16,
    dst_ip: [u8; 4],
    dst_port: u16,
    data: &[u8],
    broadcast: bool,
) -> bool {
    if !is_initialized() {
        return false;
    }
    let (pkt, total) = match build_udp(src_ip, src_port, dst_ip, dst_port, data) {
        Some(v) => v,
        None => return false,
    };
    let ok = if broadcast {
        send_ipv4_from(src_ip, dst_ip, [0xFF; 6], IP_PROTO_UDP, &pkt[..total])
    } else {
        send_ipv4_from_route(src_ip, dst_ip, IP_PROTO_UDP, &pkt[..total])
    };
    if ok {
        unsafe {
            UDP_TX = UDP_TX.wrapping_add(1);
        }
    }
    ok
}

/// Отправляет UDP на порт UDP_CMD_PORT и ждёт ответа (для команды udp).
pub fn udp_request(
    dst_ip: [u8; 4],
    dst_port: u16,
    data: &[u8],
    out: &mut [u8],
    timeout_ms: u32,
) -> Result<usize, &'static str> {
    if !is_initialized() {
        return Err("no network interface");
    }
    unsafe {
        *core::ptr::addr_of_mut!(UDP_REPLY_GOT) = false;
        *core::ptr::addr_of_mut!(UDP_REPLY_LEN) = 0;
    }
    if !udp_send(UDP_CMD_PORT, dst_ip, dst_port, data) {
        return Err("ARP/send failed");
    }
    let start = crate::pit::ticks();
    let need = (timeout_ms + 9) / 10;
    loop {
        poll();
        let got = unsafe { *core::ptr::addr_of!(UDP_REPLY_GOT) };
        if got {
            let n = unsafe { *core::ptr::addr_of!(UDP_REPLY_LEN) };
            let n = n.min(out.len());
            let buf = unsafe { &*core::ptr::addr_of!(UDP_REPLY_BUF) };
            out[..n].copy_from_slice(&buf[..n]);
            return Ok(n);
        }
        if crate::pit::ticks().wrapping_sub(start) >= need {
            return Err("udp timeout");
        }
        core::hint::spin_loop();
    }
}

/// Отправляет IPv4-сегмент с заданного адреса: локальные адреса (127.0.0.0/8
/// и собственный IP) идут через loopback-очередь, остальные — по маршруту.
pub fn send_ip_segment_from(
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    proto: u8,
    payload: &[u8],
) -> bool {
    if is_local_ip(dst_ip) {
        let src = if src_ip == [0; 4] { our_ip() } else { src_ip };
        return push_loopback(src, dst_ip, proto, payload);
    }
    if !is_initialized() {
        return false;
    }
    send_ipv4_from_route(src_ip, dst_ip, proto, payload)
}

/// Отправляет IPv4-сегмент по маршруту (локальная подсеть или шлюз).
pub fn send_ip_segment(dst_ip: [u8; 4], proto: u8, payload: &[u8]) -> bool {
    send_ip_segment_from(our_ip(), dst_ip, proto, payload)
}

/// Отправляет UDP-датаграмму из пользовательского сокета с заданного адреса.
pub fn udp_send_socket(
    src_ip: [u8; 4],
    src_port: u16,
    dst_ip: [u8; 4],
    dst_port: u16,
    data: &[u8],
) -> bool {
    if !is_local_ip(dst_ip) && !is_initialized() {
        return false;
    }
    let (pkt, total) = match build_udp(src_ip, src_port, dst_ip, dst_port, data) {
        Some(v) => v,
        None => return false,
    };
    if send_ip_segment_from(src_ip, dst_ip, IP_PROTO_UDP, &pkt[..total]) {
        unsafe {
            UDP_TX = UDP_TX.wrapping_add(1);
        }
        true
    } else {
        false
    }
}

fn send_ipv4_from_route(src_ip: [u8; 4], dst_ip: [u8; 4], proto: u8, payload: &[u8]) -> bool {
    if dst_ip == [255, 255, 255, 255] {
        return send_ipv4_from(src_ip, dst_ip, [0xFF; 6], proto, payload);
    }
    let next_hop = if same_subnet(dst_ip) { dst_ip } else { gateway() };
    let dst_mac = match arp_resolve(next_hop, 1000) {
        Some(m) => m,
        None => return false,
    };
    send_ipv4_from(src_ip, dst_ip, dst_mac, proto, payload)
}

fn handle_icmp(eth_src: [u8; 6], src_ip: [u8; 4], ttl: u8, pkt: &[u8]) {
    if pkt.len() < 8 {
        return;
    }
    if checksum(pkt) != 0 {
        return;
    }
    let typ = pkt[0];
    let code = pkt[1];
    if typ == 8 && code == 0 {
        unsafe {
            ICMP_RX_REQUESTS = ICMP_RX_REQUESTS.wrapping_add(1);
        }
        if pkt.len() > 1500 {
            return;
        }
        unsafe {
            let reply = &mut *core::ptr::addr_of_mut!(ICMP_REPLY_BUF);
            reply[..pkt.len()].copy_from_slice(pkt);
            reply[0] = 0; // echo reply
            reply[1] = 0;
            reply[2] = 0;
            reply[3] = 0;
            let csum = checksum(&reply[..pkt.len()]);
            put_be16(reply, 2, csum);
            if send_ipv4(src_ip, eth_src, IP_PROTO_ICMP, &reply[..pkt.len()]) {
                ICMP_TX_REPLIES = ICMP_TX_REPLIES.wrapping_add(1);
            }
        }
    } else if typ == 0 && code == 0 {
        unsafe {
            ICMP_RX_REPLIES = ICMP_RX_REPLIES.wrapping_add(1);
        }
        let id = be16(pkt, 4);
        let seq = be16(pkt, 6);
        unsafe {
            if PING_WAIT && id == PING_ID && seq == PING_SEQ {
                PING_GOT = true;
                PING_TTL = ttl;
                PING_BYTES = pkt.len();
                PING_TIME_MS = crate::pit::uptime_ms().wrapping_sub(PING_START_MS);
            }
        }
    }
}

fn send_ipv4_from(
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    dst_mac: [u8; 6],
    proto: u8,
    payload: &[u8],
) -> bool {
    let total = 20 + payload.len();
    if total > 1500 {
        return false;
    }
    unsafe {
        let pkt = &mut *core::ptr::addr_of_mut!(IP_TX_BUF);
        pkt[0] = 0x45;
        pkt[1] = 0;
        put_be16(pkt, 2, total as u16);
        let id = IP_ID;
        IP_ID = IP_ID.wrapping_add(1);
        put_be16(pkt, 4, id);
        put_be16(pkt, 6, 0x4000); // DF
        pkt[8] = 64; // TTL
        pkt[9] = proto;
        pkt[10] = 0;
        pkt[11] = 0;
        pkt[12..16].copy_from_slice(&src_ip);
        pkt[16..20].copy_from_slice(&dst_ip);
        let csum = checksum(&pkt[..20]);
        put_be16(pkt, 10, csum);
        pkt[20..20 + payload.len()].copy_from_slice(payload);
        let ok = send_eth(dst_mac, ETHERTYPE_IPV4, &pkt[..total]);
        if ok {
            IP_TX = IP_TX.wrapping_add(1);
        }
        ok
    }
}

fn send_ipv4(dst_ip: [u8; 4], dst_mac: [u8; 6], proto: u8, payload: &[u8]) -> bool {
    send_ipv4_from(our_ip(), dst_ip, dst_mac, proto, payload)
}

fn same_subnet(ip: [u8; 4]) -> bool {
    let mask = netmask();
    let ours = our_ip();
    for i in 0..4 {
        if (ip[i] & mask[i]) != (ours[i] & mask[i]) {
            return false;
        }
    }
    true
}

fn arp_resolve(ip: [u8; 4], timeout_ms: u32) -> Option<[u8; 6]> {
    if let Some(mac) = arp_lookup(ip) {
        return Some(mac);
    }
    let start = crate::pit::ticks();
    let timeout_ticks = (timeout_ms + 9) / 10;
    let mut last_send = start.wrapping_sub(100);
    loop {
        let now = crate::pit::ticks();
        if now.wrapping_sub(start) >= timeout_ticks {
            return None;
        }
        if now.wrapping_sub(last_send) >= 20 {
            send_arp_request(ip);
            last_send = now;
        }
        poll();
        if let Some(mac) = arp_lookup(ip) {
            return Some(mac);
        }
        core::hint::spin_loop();
    }
}

/// Отправляет ICMP echo-запросы и ждёт ответы. Возвращает 0, если был ответ.
pub fn ping(target: [u8; 4], count: usize) -> i32 {
    if !is_initialized() {
        crate::errln!("ping: network interface is not initialized");
        return 1;
    }
    let count = count.clamp(1, 20);
    let next_hop = if same_subnet(target) { target } else { gateway() };
    let dst_mac = match arp_resolve(next_hop, 1000) {
        Some(mac) => mac,
        None => {
            crate::errln!(
                "ping: ARP timeout for {}.{}.{}.{}",
                next_hop[0],
                next_hop[1],
                next_hop[2],
                next_hop[3]
            );
            return 1;
        }
    };
    crate::oprintln!(
        "PING {}.{}.{}.{} (56 bytes of data)",
        target[0],
        target[1],
        target[2],
        target[3]
    );
    let mut sent = 0u32;
    let mut received = 0u32;
    for seq in 1..=count {
        let mut icmp = [0u8; 64];
        icmp[0] = 8; // echo request
        icmp[1] = 0;
        put_be16(&mut icmp, 4, PING_ID);
        put_be16(&mut icmp, 6, seq as u16);
        for i in 8..64 {
            icmp[i] = (i as u8).wrapping_mul(7).wrapping_add(seq as u8);
        }
        let csum = checksum(&icmp);
        put_be16(&mut icmp, 2, csum);
        unsafe {
            PING_WAIT = true;
            PING_GOT = false;
            PING_SEQ = seq as u16;
            PING_TTL = 0;
            PING_BYTES = 0;
            PING_START_MS = crate::pit::uptime_ms();
        }
        let start_ticks = crate::pit::ticks();
        if send_ipv4(target, dst_mac, IP_PROTO_ICMP, &icmp) {
            sent += 1;
            unsafe {
                ICMP_TX_REQUESTS = ICMP_TX_REQUESTS.wrapping_add(1);
            }
        } else {
            crate::oprintln!("ping: send failed for icmp_seq={}", seq);
        }
        let mut got = false;
        while crate::pit::ticks().wrapping_sub(start_ticks) < 100 {
            poll();
            unsafe {
                if PING_GOT && PING_SEQ == seq as u16 {
                    got = true;
                    break;
                }
            }
            core::hint::spin_loop();
        }
        if got {
            received += 1;
            let (bytes, ttl, time_ms) = unsafe {
                (
                    *core::ptr::addr_of!(PING_BYTES),
                    *core::ptr::addr_of!(PING_TTL),
                    *core::ptr::addr_of!(PING_TIME_MS),
                )
            };
            crate::oprintln!(
                "{} bytes from {}.{}.{}.{}: icmp_seq={} ttl={} time={} ms",
                bytes,
                target[0],
                target[1],
                target[2],
                target[3],
                seq,
                ttl,
                time_ms
            );
        } else {
            crate::oprintln!("Request timeout for icmp_seq {}", seq);
        }
        if seq < count {
            let wait_start = crate::pit::ticks();
            while crate::pit::ticks().wrapping_sub(wait_start) < 50 {
                poll();
                core::hint::spin_loop();
            }
        }
    }
    unsafe {
        PING_WAIT = false;
    }
    let loss = if sent > 0 {
        (sent - received) * 100 / sent
    } else {
        100
    };
    crate::oprintln!(
        "--- {}.{}.{}.{} ping statistics ---",
        target[0],
        target[1],
        target[2],
        target[3]
    );
    crate::oprintln!(
        "{} packets transmitted, {} received, {}% packet loss",
        sent,
        received,
        loss
    );
    if received > 0 {
        0
    } else {
        1
    }
}

#[derive(Clone, Copy)]
pub struct NetStats {
    pub rx_frames: u32,
    pub tx_frames: u32,
    pub arp_rx_requests: u32,
    pub arp_rx_replies: u32,
    pub arp_tx_requests: u32,
    pub arp_tx_replies: u32,
    pub ip_rx: u32,
    pub ip_tx: u32,
    pub ip_dropped: u32,
    pub icmp_rx_requests: u32,
    pub icmp_rx_replies: u32,
    pub icmp_tx_requests: u32,
    pub icmp_tx_replies: u32,
    pub udp_rx: u32,
    pub udp_tx: u32,
}

pub fn stats() -> NetStats {
    unsafe {
        NetStats {
            rx_frames: *core::ptr::addr_of!(RX_FRAMES),
            tx_frames: *core::ptr::addr_of!(TX_FRAMES),
            arp_rx_requests: *core::ptr::addr_of!(ARP_RX_REQUESTS),
            arp_rx_replies: *core::ptr::addr_of!(ARP_RX_REPLIES),
            arp_tx_requests: *core::ptr::addr_of!(ARP_TX_REQUESTS),
            arp_tx_replies: *core::ptr::addr_of!(ARP_TX_REPLIES),
            ip_rx: *core::ptr::addr_of!(IP_RX),
            ip_tx: *core::ptr::addr_of!(IP_TX),
            ip_dropped: *core::ptr::addr_of!(IP_DROPPED),
            icmp_rx_requests: *core::ptr::addr_of!(ICMP_RX_REQUESTS),
            icmp_rx_replies: *core::ptr::addr_of!(ICMP_RX_REPLIES),
            icmp_tx_requests: *core::ptr::addr_of!(ICMP_TX_REQUESTS),
            icmp_tx_replies: *core::ptr::addr_of!(ICMP_TX_REPLIES),
            udp_rx: *core::ptr::addr_of!(UDP_RX),
            udp_tx: *core::ptr::addr_of!(UDP_TX),
        }
    }
}
