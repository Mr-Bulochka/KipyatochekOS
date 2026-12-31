// Сетевые команды shell: ifconfig/ip, arp, ping, netstat, dhcp, dns, tcp, udp.

use crate::dhcp;
use crate::dns;
use crate::e1000;
use crate::net;
use crate::socket;
use crate::tcp;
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

fn print_ip_config() {
    let ip = net::our_ip();
    let mask = net::netmask();
    let gw = net::gateway();
    let dns = net::dns_server();
    oprintln!("    IP:  {}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
    oprintln!("    Mask: {}.{}.{}.{}", mask[0], mask[1], mask[2], mask[3]);
    oprintln!("    GW:  {}.{}.{}.{}", gw[0], gw[1], gw[2], gw[3]);
    oprintln!("    DNS: {}.{}.{}.{}", dns[0], dns[1], dns[2], dns[3]);
    match dhcp::last_lease() {
        Some(l) => oprintln!(
            "    DHCP: bound via {}.{}.{}.{} lease {}s",
            l.server[0], l.server[1], l.server[2], l.server[3], l.lease_secs
        ),
        None => oprintln!("    DHCP: not bound (static config)"),
    }
}

pub fn ifconfig(args: &[&str]) -> i32 {
    if !net::is_initialized() {
        oprintln!("eth0: no network interface (e1000 not found)");
        oprintln!("hint: run QEMU with -netdev user,id=n0 -device e1000,netdev=n0");
        return 1;
    }
    if !args.is_empty() {
        if args[0] == "dhcp" {
            return dhcp_cmd(&[]);
        }
        let ip = match net::parse_ipv4(args[0]) {
            Some(v) => v,
            None => {
                errln!("ifconfig: bad IPv4 address '{}'", args[0]);
                return 2;
            }
        };
        let mut mask = net::netmask();
        let mut gw = net::gateway();
        if args.len() >= 2 {
            match net::parse_ipv4(args[1]) {
                Some(v) => mask = v,
                None => {
                    errln!("ifconfig: bad netmask '{}'", args[1]);
                    return 2;
                }
            }
        }
        if args.len() >= 3 {
            match net::parse_ipv4(args[2]) {
                Some(v) => gw = v,
                None => {
                    errln!("ifconfig: bad gateway '{}'", args[2]);
                    return 2;
                }
            }
        }
        net::set_ip_config(ip, mask, gw, net::dns_server());
        oprintln!("eth0: configured");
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
    print_ip_config();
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
            let gw = net::gateway();
            let ip = net::our_ip();
            let mask = net::netmask();
            let prefix = mask.iter().map(|b| b.count_ones()).sum::<u32>();
            oprintln!(
                "default via {}.{}.{}.{} dev eth0",
                gw[0], gw[1], gw[2], gw[3]
            );
            oprintln!(
                "{}.{}.{}.{}/{} dev eth0",
                ip[0], ip[1], ip[2], ip[3], prefix
            );
            0
        }
        "set" => {
            if args.len() < 2 {
                errln!("usage: ip set <ip> [mask] [gw]");
                return 2;
            }
            let mut a: [&str; 3] = ["", "255.255.255.0", ""];
            let n = (args.len() - 1).min(3);
            for i in 0..n {
                a[i] = args[i + 1];
            }
            ifconfig(&a[..n.max(2)])
        }
        _ => {
            errln!("usage: ip [addr|link|route|set <ip> [mask] [gw]]");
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
    let (tcp_rx, tcp_tx) = tcp::stats();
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
    oprintln!("  UDP: rx={} tx={}", s.udp_rx, s.udp_tx);
    oprintln!("  TCP: rx segments={} tx segments={}", tcp_rx, tcp_tx);
    let ss = socket::stats();
    oprintln!(
        "  Sockets: tcp active={} listeners={} rx/tx bytes={}/{}, udp={} rx/tx dgrams={}/{}",
        ss.tcp_active,
        ss.tcp_listeners,
        ss.tcp_rx_bytes,
        ss.tcp_tx_bytes,
        ss.udp_socks,
        ss.udp_rx_dgrams,
        ss.udp_tx_dgrams
    );
    let (lo_rx, lo_tx) = net::loopback_stats();
    oprintln!("  Loopback: rx/tx packets={}/{}", lo_rx, lo_tx);
    let ip = net::our_ip();
    let gw = net::gateway();
    let dns = net::dns_server();
    oprintln!(
        "  Config: ip {}.{}.{}.{} gw {}.{}.{}.{} dns {}.{}.{}.{} dhcp {}",
        ip[0], ip[1], ip[2], ip[3],
        gw[0], gw[1], gw[2], gw[3],
        dns[0], dns[1], dns[2], dns[3],
        if dhcp::is_bound() { "bound" } else { "static" }
    );
    oprintln!("ARP table:");
    print_arp_table();
    0
}

pub fn dhcp_cmd(args: &[&str]) -> i32 {
    if !net::is_initialized() {
        errln!("dhcp: network interface is not initialized");
        return 1;
    }
    if args.first() == Some(&"status") || args.first() == Some(&"show") {
        print_ip_config();
        return 0;
    }
    match dhcp::run(1500) {
        Ok(l) => {
            oprintln!(
                "dhcp: bound {}.{}.{}.{} mask {}.{}.{}.{} gw {}.{}.{}.{} dns {}.{}.{}.{} server {}.{}.{}.{} lease {}s",
                l.ip[0], l.ip[1], l.ip[2], l.ip[3],
                l.mask[0], l.mask[1], l.mask[2], l.mask[3],
                l.gw[0], l.gw[1], l.gw[2], l.gw[3],
                l.dns[0], l.dns[1], l.dns[2], l.dns[3],
                l.server[0], l.server[1], l.server[2], l.server[3],
                l.lease_secs
            );
            0
        }
        Err(e) => {
            errln!("dhcp: {}", e);
            1
        }
    }
}

pub fn dns_cmd(args: &[&str]) -> i32 {
    if !net::is_initialized() {
        errln!("dns: network interface is not initialized");
        return 1;
    }
    if args.is_empty() {
        let s = net::dns_server();
        oprintln!("dns server: {}.{}.{}.{}", s[0], s[1], s[2], s[3]);
        errln!("usage: dns <name> | dns server <ip>");
        return 2;
    }
    if args[0] == "server" {
        if args.len() < 2 {
            let s = net::dns_server();
            oprintln!("dns server: {}.{}.{}.{}", s[0], s[1], s[2], s[3]);
            return 0;
        }
        match net::parse_ipv4(args[1]) {
            Some(ip) => {
                net::set_dns_server(ip);
                oprintln!("dns server: {}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
                0
            }
            None => {
                errln!("dns: bad IPv4 address '{}'", args[1]);
                2
            }
        }
    } else {
        let name = args[0];
        match dns::resolve(name, 2000) {
            Ok(ip) => {
                oprintln!("dns: {} -> {}.{}.{}.{}", name, ip[0], ip[1], ip[2], ip[3]);
                0
            }
            Err(e) => {
                errln!("dns: {}: {}", name, e);
                1
            }
        }
    }
}

pub fn tcp_cmd(args: &[&str]) -> i32 {
    if !net::is_initialized() {
        errln!("tcp: network interface is not initialized");
        return 1;
    }
    if args.len() < 2 {
        errln!("usage: tcp <ip> <port> [text...]");
        return 2;
    }
    let ip = match net::parse_ipv4(args[0]) {
        Some(v) => v,
        None => {
            errln!("tcp: bad IPv4 address '{}'", args[0]);
            return 2;
        }
    };
    let port = match textutil::parse_i64(args[1]) {
        Some(v) if v > 0 && v < 65536 => v as u16,
        _ => {
            errln!("tcp: bad port '{}'", args[1]);
            return 2;
        }
    };
    let mut text = [0u8; 1024];
    let mut len = 0usize;
    if args.len() > 2 {
        for (i, a) in args[2..].iter().enumerate() {
            if i > 0 && len < text.len() {
                text[len] = b' ';
                len += 1;
            }
            let b = a.as_bytes();
            let n = b.len().min(text.len() - len);
            text[len..len + n].copy_from_slice(&b[..n]);
            len += n;
        }
    } else {
        let d = b"hello from kos";
        text[..d.len()].copy_from_slice(d);
        len = d.len();
    }
    match tcp::connect(ip, port, 1800) {
        Ok(()) => {
            oprintln!(
                "tcp: connected to {}.{}.{}.{}:{}",
                ip[0], ip[1], ip[2], ip[3], port
            );
        }
        Err(e) => {
            errln!("tcp: connect failed: {}", e);
            return 1;
        }
    }
    match tcp::send(&text[..len]) {
        Ok(n) => oprintln!("tcp: sent {} bytes", n),
        Err(e) => {
            errln!("tcp: send failed: {}", e);
            tcp::close();
            return 1;
        }
    }
    let mut buf = [0u8; 1024];
    let mut total = 0usize;
    let mut first = true;
    loop {
        match tcp::recv(&mut buf, if first { 1500 } else { 400 }) {
            Ok(0) => break,
            Ok(n) => {
                first = false;
                total += n;
                let s = core::str::from_utf8(&buf[..n]).unwrap_or("<binary>");
                oprintln!("tcp: recv {} bytes: {}", n, s.trim_end());
            }
            Err(_) => break,
        }
    }
    oprintln!("tcp: total received {} bytes", total);
    tcp::close();
    if total > 0 { 0 } else { 1 }
}

pub fn udp_cmd(args: &[&str]) -> i32 {
    if !net::is_initialized() {
        errln!("udp: network interface is not initialized");
        return 1;
    }
    if args.len() < 3 {
        errln!("usage: udp <ip> <port> <text...>");
        return 2;
    }
    let ip = match net::parse_ipv4(args[0]) {
        Some(v) => v,
        None => {
            errln!("udp: bad IPv4 address '{}'", args[0]);
            return 2;
        }
    };
    let port = match textutil::parse_i64(args[1]) {
        Some(v) if v > 0 && v < 65536 => v as u16,
        _ => {
            errln!("udp: bad port '{}'", args[1]);
            return 2;
        }
    };
    let mut text = [0u8; 1024];
    let mut len = 0usize;
    for (i, a) in args[2..].iter().enumerate() {
        if i > 0 && len < text.len() {
            text[len] = b' ';
            len += 1;
        }
        let b = a.as_bytes();
        let n = b.len().min(text.len() - len);
        text[len..len + n].copy_from_slice(&b[..n]);
        len += n;
    }
    let mut reply = [0u8; 1024];
    match net::udp_request(ip, port, &text[..len], &mut reply, 1800) {
        Ok(n) => {
            let s = core::str::from_utf8(&reply[..n]).unwrap_or("<binary>");
            oprintln!(
                "udp: sent {} bytes to {}.{}.{}.{}:{}, got {} bytes: {}",
                len,
                ip[0], ip[1], ip[2], ip[3],
                port,
                n,
                s.trim_end()
            );
            0
        }
        Err(e) => {
            errln!("udp: {}", e);
            1
        }
    }
}
