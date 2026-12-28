// Сетевые команды shell: ifconfig/ip, arp, ping, netstat.

use crate::e1000;
use crate::net;
use crate::textutil;
use crate::{errln, oprintln};

fn print_arp_table() {
    let entries = net::arp_entries();
    let mut count = 0usize;
    oprintln!("Address          HWtype  HWaddress           Flags");
    for e in entries.iter() {
        if e.valid {
            oprintln!(
                "{}.{}.{}.{}  ether   {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}  complete",
                e.ip[0],
                e.ip[1],
                e.ip[2],
                e.ip[3],
                e.mac[0],
                e.mac[1],
                e.mac[2],
                e.mac[3],
                e.mac[4],
                e.mac[5]
            );
            count += 1;
        }
    }
    if count == 0 {
        oprintln!("(arp table is empty)");
    }
}

pub fn ifconfig(_args: &[&str]) -> i32 {
    if !net::is_initialized() {
        oprintln!("eth0: no network interface (e1000 not found)");
        oprintln!("hint: run QEMU with -netdev user,id=n0 -device e1000,netdev=n0");
        return 1;
    }
    let mac = net::mac();
    let stats = net::stats();
    let link = if net::link_up() { "up" } else { "down" };
    if let Some(d) = net::pci_info() {
        oprintln!(
            "eth0: {} (PCI {:02x}:{:02x}.{}, {:04x}:{:04x}) link {}",
            net::driver_name(),
            d.bus,
            d.dev,
            d.func,
            d.vendor,
            d.device,
            link
        );
    } else {
        oprintln!("eth0: {} link {}", net::driver_name(), link);
    }
    oprintln!(
        "    MAC: {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        mac[0],
        mac[1],
        mac[2],
        mac[3],
        mac[4],
        mac[5]
    );
    oprintln!(
        "    IP:  {}.{}.{}.{}",
        net::OUR_IP[0],
        net::OUR_IP[1],
        net::OUR_IP[2],
        net::OUR_IP[3]
    );
    oprintln!(
        "    Mask: {}.{}.{}.{}",
        net::NETMASK[0],
        net::NETMASK[1],
        net::NETMASK[2],
        net::NETMASK[3]
    );
    oprintln!(
        "    GW:  {}.{}.{}.{}",
        net::GATEWAY[0],
        net::GATEWAY[1],
        net::GATEWAY[2],
        net::GATEWAY[3]
    );
    oprintln!(
        "    RX: {} frames, TX: {} frames, errors: rx={} tx={}",
        stats.rx_frames,
        stats.tx_frames,
        e1000::stats().rx_errors,
        e1000::stats().tx_errors
    );
    0
}

pub fn ip(args: &[&str]) -> i32 {
    if args.is_empty() {
        return ifconfig(&[]);
    }
    match args[0] {
        "addr" | "a" | "link" | "l" => ifconfig(&[]),
        "route" | "r" => {
            if !net::is_initialized() {
                errln!("ip: network interface is not initialized");
                return 1;
            }
            oprintln!(
                "default via {}.{}.{}.{} dev eth0",
                net::GATEWAY[0],
                net::GATEWAY[1],
                net::GATEWAY[2],
                net::GATEWAY[3]
            );
            oprintln!(
                "{}.{}.{}.0/24 dev eth0",
                net::OUR_IP[0],
                net::OUR_IP[1],
                net::OUR_IP[2]
            );
            0
        }
        _ => {
            errln!("usage: ip [addr|link|route]");
            2
        }
    }
}

pub fn arp(args: &[&str]) -> i32 {
    if args.first() == Some(&"-c") || args.first() == Some(&"-d") {
        net::arp_clear();
        oprintln!("arp: table cleared");
        return 0;
    }
    if !args.is_empty() {
        errln!("usage: arp [-c]");
        return 2;
    }
    if !net::is_initialized() {
        errln!("arp: network interface is not initialized");
        return 1;
    }
    print_arp_table();
    0
}

pub fn ping(args: &[&str]) -> i32 {
    let mut count = 4usize;
    let mut target: Option<&str> = None;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == "-c" {
            if i + 1 >= args.len() {
                errln!("ping: -c requires a count");
                return 2;
            }
            match textutil::parse_i64(args[i + 1]) {
                Some(v) if v >= 1 => count = v as usize,
                _ => {
                    errln!("ping: bad count '{}'", args[i + 1]);
                    return 2;
                }
            }
            i += 2;
        } else if a.starts_with('-') {
            errln!("ping: unknown option '{}'", a);
            return 2;
        } else if target.is_none() {
            target = Some(a);
            i += 1;
        } else {
            match textutil::parse_i64(a) {
                Some(v) if v >= 1 => {
                    count = v as usize;
                    i += 1;
                }
                _ => {
                    errln!("ping: unexpected argument '{}'", a);
                    return 2;
                }
            }
        }
    }
    let target = match target {
        Some(t) => t,
        None => {
            errln!("usage: ping [-c count] <ip>");
            return 2;
        }
    };
    let ip = match net::parse_ipv4(target) {
        Some(ip) => ip,
        None => {
            errln!("ping: bad IPv4 address '{}'", target);
            return 2;
        }
    };
    net::ping(ip, count)
}

pub fn netstat(_args: &[&str]) -> i32 {
    if !net::is_initialized() {
        errln!("netstat: network interface is not initialized");
        return 1;
    }
    let s = net::stats();
    let e = e1000::stats();
    let mac = net::mac();
    oprintln!("Network statistics:");
    oprintln!(
        "  eth0: {} link {}, MAC {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        net::driver_name(),
        if net::link_up() { "up" } else { "down" },
        mac[0],
        mac[1],
        mac[2],
        mac[3],
        mac[4],
        mac[5]
    );
    oprintln!(
        "  RX frames: {} (e1000 rx={}, errors={})",
        s.rx_frames,
        e.rx_packets,
        e.rx_errors
    );
    oprintln!(
        "  TX frames: {} (e1000 tx={}, errors={})",
        s.tx_frames,
        e.tx_packets,
        e.tx_errors
    );
    oprintln!(
        "  ARP: rx req={} rep={}, tx req={} rep={}",
        s.arp_rx_requests,
        s.arp_rx_replies,
        s.arp_tx_requests,
        s.arp_tx_replies
    );
    oprintln!("  IPv4: rx={} tx={} dropped={}", s.ip_rx, s.ip_tx, s.ip_dropped);
    oprintln!(
        "  ICMP: rx req={} rep={}, tx req={} rep={}",
        s.icmp_rx_requests,
        s.icmp_rx_replies,
        s.icmp_tx_requests,
        s.icmp_tx_replies
    );
    oprintln!("ARP table:");
    print_arp_table();
    0
}
