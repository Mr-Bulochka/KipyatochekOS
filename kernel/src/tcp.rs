// Совместимый фасад TCP для shell-команды `tcp` и netstat: теперь весь
// TCP-стек (клиент, сервер, несколько соединений, loopback) живёт в socket.rs.

use crate::net;
use crate::pit;
use crate::sched;
use crate::socket;

static mut LEGACY_SOCK: i32 = -1;

pub fn connect(dst_ip: [u8; 4], dst_port: u16, timeout_ms: u32) -> Result<(), &'static str> {
    close();
    if !net::is_initialized() {
        return Err("no network interface");
    }
    if net::our_ip() == [0; 4] {
        return Err("no IP address");
    }
    let id = match socket::create(socket::SOCK_STREAM) {
        Some(i) => i,
        None => return Err("no free sockets"),
    };
    if let Err(e) = socket::start_connect(id, dst_ip, dst_port, timeout_ms) {
        socket::unref(id);
        return Err(e);
    }
    let start = pit::ticks();
    let need = (timeout_ms + 9) / 10 + 5;
    loop {
        net::poll();
        match socket::connect_progress(id) {
            socket::ConnectResult::Done => {
                unsafe {
                    *core::ptr::addr_of_mut!(LEGACY_SOCK) = id as i32;
                }
                return Ok(());
            }
            socket::ConnectResult::Pending => {
                if pit::ticks().wrapping_sub(start) >= need {
                    socket::unref(id);
                    return Err("connect timeout");
                }
                sched::sleep_ticks(1);
            }
            socket::ConnectResult::Refused => {
                socket::unref(id);
                return Err("connection refused");
            }
            socket::ConnectResult::Timeout => {
                socket::unref(id);
                return Err("connect timeout");
            }
        }
    }
}

pub fn send(data: &[u8]) -> Result<usize, &'static str> {
    let id = unsafe { *core::ptr::addr_of!(LEGACY_SOCK) };
    if id < 0 {
        return Err("not connected");
    }
    let sock = id as usize;
    let mut off = 0usize;
    while off < data.len() {
        let chunk = (data.len() - off).min(1400);
        if let Err(e) = socket::send_begin(sock, &data[off..off + chunk]) {
            return Err(e);
        }
        loop {
            net::poll();
            match socket::send_progress(sock) {
                socket::SendProgress::Done => break,
                socket::SendProgress::Pending => sched::sleep_ticks(1),
                socket::SendProgress::Reset => return Err("connection reset"),
                socket::SendProgress::Timeout => return Err("send timeout"),
            }
        }
        off += chunk;
    }
    Ok(off)
}

pub fn recv(out: &mut [u8], timeout_ms: u32) -> Result<usize, &'static str> {
    let id = unsafe { *core::ptr::addr_of!(LEGACY_SOCK) };
    if id < 0 {
        return Err("not connected");
    }
    let sock = id as usize;
    let start = pit::ticks();
    let need = (timeout_ms + 9) / 10;
    loop {
        net::poll();
        match socket::recv_try(sock, out) {
            socket::RecvResult::Data(n) => return Ok(n),
            socket::RecvResult::Eof => return Ok(0),
            socket::RecvResult::Error => return Ok(0),
            socket::RecvResult::Pending => {
                if pit::ticks().wrapping_sub(start) >= need {
                    return Err("recv timeout");
                }
                sched::sleep_ticks(1);
            }
        }
    }
}

pub fn close() {
    let id = unsafe {
        let old = *core::ptr::addr_of!(LEGACY_SOCK);
        *core::ptr::addr_of_mut!(LEGACY_SOCK) = -1;
        old
    };
    if id >= 0 {
        socket::unref(id as usize);
        for _ in 0..3 {
            net::poll();
        }
    }
}

pub fn stats() -> (u32, u32) {
    let s = socket::stats();
    (s.tcp_rx_segs, s.tcp_tx_segs)
}
