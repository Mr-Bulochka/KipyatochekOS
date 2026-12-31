// Системные команды и развлечения: uptime, mem, ps, color, cpuid, date,
// uname, env, alias, help, reboot, banner, cowsay, coffee и т.д.

use crate::io::{outb, outw};
use crate::ramfs;
use crate::rng;
use crate::textutil;
use crate::{allocator, commands, console, cpuid, errln, memory, oprint, oprintln, out};
use crate::{job, keyboard, pit, rtc, sched, shell, state, user};

pub fn uptime(_args: &[&str]) -> i32 {
    let ms = pit::uptime_ms();
    oprintln!(
        "uptime: {}.{:02} s ({} ticks at {} Hz)",
        ms / 1000,
        (ms % 1000) / 10,
        pit::ticks(),
        pit::TICK_HZ
    );
    0
}

pub fn ticks(_args: &[&str]) -> i32 {
    oprintln!(
        "ticks: {} (PIT {} Hz, uptime {} ms)",
        pit::ticks(),
        pit::TICK_HZ,
        pit::uptime_ms()
    );
    0
}

pub fn mem(_args: &[&str]) -> i32 {
    let total_kb = memory::total_kb();
    oprintln!(
        "RAM total: {} MiB ({} KiB, from multiboot)",
        memory::total_mb(),
        total_kb
    );
    oprintln!(
        "paging: {} (identity map 0..{} MiB, 4 KiB pages)",
        if memory::paging_enabled() { "enabled" } else { "disabled" },
        memory::mapped_mb()
    );
    let total = allocator::total_bytes();
    let used = allocator::used_bytes();
    let free = allocator::free_bytes();
    oprintln!(
        "heap: {} KiB total, {} bytes used, {} bytes free ({}%)",
        total / 1024,
        used,
        free,
        if total > 0 { used * 100 / total } else { 0 }
    );
    oprintln!(
        "ramfs: {} entries ({} files, {} dirs), {} bytes data",
        ramfs::entry_count(),
        ramfs::file_count(),
        ramfs::dir_count(),
        ramfs::data_bytes()
    );
    let ps = user::pool_stats();
    oprintln!(
        "user pool: {}/{} pages ({} KiB), peak {} pages, shared {} (peak {}), cow faults {} (copies {}, reuse {}), fork shared {}, demand faults {}",
        ps.used,
        ps.total,
        ps.used * 4,
        ps.peak,
        ps.shared,
        ps.shared_peak,
        ps.cow_faults,
        ps.cow_copies,
        ps.cow_reuse,
        ps.fork_shared,
        ps.demand_faults
    );
    0
}

pub fn free(_args: &[&str]) -> i32 {
    let total = allocator::total_bytes();
    let used = allocator::used_bytes();
    let free = allocator::free_bytes();
    oprintln!("              total        used        free");
    oprintln!(
        "RAM (MiB)     {:>5}           -           -",
        memory::total_mb()
    );
    oprintln!(
        "Heap (KiB)    {:>5}       {:>5}       {:>5}",
        total / 1024,
        used / 1024,
        free / 1024
    );
    oprintln!(
        "Ramfs         {} entries, {} bytes data",
        ramfs::entry_count(),
        ramfs::data_bytes()
    );
    0
}

pub fn lsmem(_args: &[&str]) -> i32 {
    oprintln!("RAM: {} MiB ({} KiB)", memory::total_mb(), memory::total_kb());
    oprintln!("Mapped: 0..{} MiB identity, 4 KiB pages", memory::mapped_mb());
    oprintln!(
        "Heap: {} KiB total, {} bytes used, {} bytes free",
        allocator::total_bytes() / 1024,
        allocator::used_bytes(),
        allocator::free_bytes()
    );
    oprintln!(
        "Ramfs: {}/{} entries, {} bytes file data",
        ramfs::entry_count(),
        ramfs::MAX_ENTRIES,
        ramfs::data_bytes()
    );
    let ps = user::pool_stats();
    oprintln!(
        "User pool: {}/{} pages, peak {}, shared {} (peak {}), CoW faults {} (copies {}, reuse {}), fork shared {}, demand faults {}",
        ps.used,
        ps.total,
        ps.peak,
        ps.shared,
        ps.shared_peak,
        ps.cow_faults,
        ps.cow_copies,
        ps.cow_reuse,
        ps.fork_shared,
        ps.demand_faults
    );
    0
}

pub fn ps(_args: &[&str]) -> i32 {
    sched::print_tasks();
    0
}

fn parse_signal(arg: &str) -> Option<u32> {
    let name = arg.strip_prefix('-')?;
    match name {
        "1" | "HUP" | "hup" | "SIGHUP" => Some(user::SIGHUP),
        "2" | "INT" | "int" | "SIGINT" => Some(user::SIGINT),
        "3" | "QUIT" | "quit" | "SIGQUIT" => Some(user::SIGQUIT),
        "9" | "KILL" | "kill" | "SIGKILL" => Some(user::SIGKILL),
        "10" | "USR1" | "usr1" | "SIGUSR1" => Some(user::SIGUSR1),
        "12" | "USR2" | "usr2" | "SIGUSR2" => Some(user::SIGUSR2),
        "13" | "PIPE" | "pipe" | "SIGPIPE" => Some(user::SIGPIPE),
        "14" | "ALRM" | "alrm" | "SIGALRM" => Some(user::SIGALRM),
        "15" | "TERM" | "term" | "SIGTERM" => Some(user::SIGTERM),
        "17" | "CHLD" | "chld" | "SIGCHLD" => Some(user::SIGCHLD),
        "18" | "CONT" | "cont" | "SIGCONT" => Some(user::SIGCONT),
        "19" | "STOP" | "stop" | "SIGSTOP" => Some(user::SIGSTOP),
        "20" | "TSTP" | "tstp" | "SIGTSTP" => Some(user::SIGTSTP),
        _ => None,
    }
}

pub fn kill(args: &[&str]) -> i32 {
    let mut sig = user::SIGTERM;
    let mut pid_arg = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i].starts_with('-') {
            if let Some(s) = parse_signal(args[i]) {
                sig = s;
            } else if pid_arg.is_none() {
                pid_arg = Some(args[i]);
            } else {
                errln!("kill: unknown signal '{}'", args[i]);
                return 2;
            }
        } else if pid_arg.is_none() {
            pid_arg = Some(args[i]);
        } else {
            errln!("usage: kill [-SIG] <pid>");
            return 2;
        }
        i += 1;
    }
    let pid_str = match pid_arg {
        Some(p) => p,
        None => {
            errln!("usage: kill [-SIG] <pid>");
            return 2;
        }
    };
    let pid_i = match textutil::parse_i64(pid_str) {
        Some(v) => v,
        None => {
            errln!("kill: bad pid '{}'", pid_str);
            return 2;
        }
    };
    if pid_i < 0 {
        let pgid = (-pid_i) as usize;
        let n = user::send_signal_group(pgid, sig);
        if n == 0 {
            errln!("kill: {}: no such process group", pid_i);
            return 1;
        }
        oprintln!("kill: sent {} to group {} ({} processes)", signal_name(sig), pgid, n);
        return 0;
    }
    let pid = pid_i as usize;
    if pid == 2 {
        // demo — задача ядра, её просто останавливаем.
        return match sched::kill(pid) {
            Ok(()) => {
                oprintln!("killed pid {}", pid);
                0
            }
            Err(e) => {
                errln!("kill: {}: {}", pid, e);
                1
            }
        };
    }
    if pid == 0 || pid == 1 {
        errln!("kill: {}: cannot kill {}", pid, if pid == 0 { "shell" } else { "idle" });
        return 1;
    }
    match user::send_signal(pid, sig) {
        Ok(()) => {
            oprintln!("kill: sent {} to pid {}", signal_name(sig), pid);
            0
        }
        Err(e) => {
            errln!("kill: {}: {}", pid, e);
            1
        }
    }
}

fn signal_name(sig: u32) -> &'static str {
    match sig {
        user::SIGHUP => "SIGHUP",
        user::SIGINT => "SIGINT",
        user::SIGQUIT => "SIGQUIT",
        user::SIGKILL => "SIGKILL",
        user::SIGUSR1 => "SIGUSR1",
        user::SIGUSR2 => "SIGUSR2",
        user::SIGPIPE => "SIGPIPE",
        user::SIGALRM => "SIGALRM",
        user::SIGTERM => "SIGTERM",
        user::SIGCHLD => "SIGCHLD",
        user::SIGCONT => "SIGCONT",
        user::SIGSTOP => "SIGSTOP",
        user::SIGTSTP => "SIGTSTP",
        _ => "signal",
    }
}

fn parse_job_id(args: &[&str]) -> Result<Option<usize>, &'static str> {
    if args.is_empty() {
        return Ok(job::default_job());
    }
    if args.len() > 1 {
        return Err("usage: fg [job] / bg [job]");
    }
    let s = args[0].strip_prefix('%').unwrap_or(args[0]);
    match textutil::parse_i64(s) {
        Some(v) if v > 0 => Ok(Some(v as usize)),
        _ => Err("bad job id"),
    }
}

pub fn jobs(_args: &[&str]) -> i32 {
    job::print_jobs();
    0
}

pub fn fg(args: &[&str]) -> i32 {
    job::update();
    let id = match parse_job_id(args) {
        Ok(Some(id)) => id,
        Ok(None) => {
            errln!("fg: no current job");
            return 1;
        }
        Err(e) => {
            errln!("fg: {}", e);
            return 2;
        }
    };
    let j = match job::get(id) {
        Some(j) => *j,
        None => {
            errln!("fg: {}: no such job", id);
            return 1;
        }
    };
    if j.state == job::JobState::Done {
        let code = sched::status_to_code(j.status);
        oprintln!("[{}] Done (exit {})  {}", j.id, code, j.name_str());
        job::remove(id);
        return code;
    }
    sched::set_foreground_pgid(j.pgid);
    if j.state == job::JobState::Stopped {
        user::send_signal_group(j.pgid, user::SIGCONT);
    }
    let code = sched::wait_pid(j.leader);
    sched::set_foreground(0);
    job::update();
    if sched::task_is_job_stopped(j.leader) {
        let sig = sched::task_stop_sig(j.leader);
        oprintln!("[{}] Stopped (signal {})  {}", id, sig, j.name_str());
        return 128 + sig as i32;
    }
    let status = sched::task_exit_status(j.leader);
    let code = if status & 0x7f != 0 && status & 0x7f != 0x7f {
        oprintln!(
            "fg: {} killed by signal {} (status 0x{:04x})",
            j.name_str(),
            status & 0x7f,
            status
        );
        sched::status_to_code(status)
    } else {
        oprintln!(
            "fg: {} exited with code {} (status 0x{:04x})",
            j.name_str(),
            code,
            status
        );
        code
    };
    job::remove(id);
    code
}

pub fn bg(args: &[&str]) -> i32 {
    job::update();
    let id = match parse_job_id(args) {
        Ok(Some(id)) => id,
        Ok(None) => {
            errln!("bg: no current job");
            return 1;
        }
        Err(e) => {
            errln!("bg: {}", e);
            return 2;
        }
    };
    let j = match job::get(id) {
        Some(j) => *j,
        None => {
            errln!("bg: {}: no such job", id);
            return 1;
        }
    };
    if j.state == job::JobState::Done {
        errln!("bg: {}: job has terminated", id);
        return 1;
    }
    if j.state == job::JobState::Stopped {
        user::send_signal_group(j.pgid, user::SIGCONT);
    }
    oprintln!("[{}] {} &", id, j.name_str());
    0
}

fn parse_color(s: &str) -> Option<u8> {
    if let Ok(n) = s.parse::<u8>() {
        if n < 16 {
            return Some(n);
        }
    }
    let names: [(&str, u8); 22] = [
        ("black", 0),
        ("blue", 1),
        ("green", 2),
        ("cyan", 3),
        ("red", 4),
        ("magenta", 5),
        ("brown", 6),
        ("lightgray", 7),
        ("lightgrey", 7),
        ("gray", 7),
        ("grey", 7),
        ("darkgray", 8),
        ("darkgrey", 8),
        ("lightblue", 9),
        ("lightgreen", 10),
        ("lightcyan", 11),
        ("lightred", 12),
        ("pink", 13),
        ("lightmagenta", 13),
        ("yellow", 14),
        ("white", 15),
        ("", 0),
    ];
    for (name, value) in names {
        if !name.is_empty() && s.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
    None
}

pub fn color(args: &[&str]) -> i32 {
    if args.len() < 2 {
        let c = console::vga().color();
        oprintln!("current colors: fg={} bg={}", c & 0x0F, c >> 4);
        oprintln!("usage: color <fg> <bg>  (0-15 or black/blue/green/cyan/red/magenta/brown/lightgray/darkgray/lightblue/lightgreen/lightcyan/lightred/pink/yellow/white)");
        return 0;
    }
    match (parse_color(args[0]), parse_color(args[1])) {
        (Some(fg), Some(bg)) => {
            console::vga().set_color(fg, bg);
            oprintln!("colors set: fg={} bg={}", fg, bg);
            0
        }
        _ => {
            errln!("bad color; use 0-15 or a color name");
            2
        }
    }
}

pub fn cpuid_cmd(_args: &[&str]) -> i32 {
    cpuid::print_info();
    0
}

pub fn date(_args: &[&str]) -> i32 {
    let dt = rtc::read();
    oprintln!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} (CMOS RTC, UTC)",
        dt.year,
        dt.month,
        dt.day,
        dt.hour,
        dt.minute,
        dt.second
    );
    0
}

pub fn uname(args: &[&str]) -> i32 {
    if args.is_empty() {
        oprintln!("kOS");
        return 0;
    }
    let mut first = true;
    for &a in args {
        if a == "-a" {
            oprintln!("kOS {} 0.10 i686 (Rust no_std, milestone 10)", state::get("HOSTNAME").unwrap_or("kos"));
            return 0;
        }
        let part = match a {
            "-s" | "-o" => "kOS",
            "-n" => state::get("HOSTNAME").unwrap_or("kos"),
            "-r" => "0.10",
            "-m" => "i686",
            "-v" => "milestone 10",
            _ => {
                errln!("uname: unknown option {}", a);
                return 2;
            }
        };
        if !first {
            oprint!(" ");
        }
        first = false;
        oprint!("{}", part);
    }
    oprintln!();
    0
}

pub fn whoami(_args: &[&str]) -> i32 {
    oprintln!("{}", state::get("USER").unwrap_or("root"));
    0
}

pub fn hostname(args: &[&str]) -> i32 {
    if args.is_empty() {
        oprintln!("{}", state::get("HOSTNAME").unwrap_or("kos"));
        return 0;
    }
    if args.len() > 1 {
        errln!("usage: hostname [name]");
        return 2;
    }
    match state::set("HOSTNAME", args[0]) {
        Ok(()) => {
            oprintln!("hostname: {}", args[0]);
            0
        }
        Err(e) => {
            errln!("hostname: {}", e);
            1
        }
    }
}

pub fn history(args: &[&str]) -> i32 {
    if args.first() == Some(&"-c") {
        shell::clear_history();
        return 0;
    }
    shell::print_history();
    0
}

pub fn alias(args: &[&str]) -> i32 {
    if args.is_empty() {
        state::print_aliases();
        return 0;
    }
    let mut status = 0;
    for &a in args {
        match a.find('=') {
            Some(pos) => {
                let name = &a[..pos];
                let val = &a[pos + 1..];
                if let Err(e) = state::alias_set(name, val) {
                    errln!("alias: {}: {}", name, e);
                    status = 1;
                }
            }
            None => match state::alias_get(a) {
                Some(v) => oprintln!("{}='{}'", a, v),
                None => {
                    errln!("alias: {}: not found", a);
                    status = 1;
                }
            },
        }
    }
    status
}

pub fn unalias(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: unalias <name>... | -a");
        return 2;
    }
    if args[0] == "-a" {
        state::alias_clear();
        return 0;
    }
    let mut status = 0;
    for &a in args {
        if !state::alias_remove(a) {
            errln!("unalias: {}: not found", a);
            status = 1;
        }
    }
    status
}

pub fn env(_args: &[&str]) -> i32 {
    state::print_vars();
    0
}

pub fn set_cmd(args: &[&str]) -> i32 {
    if args.is_empty() {
        state::print_vars();
        return 0;
    }
    set_vars(args)
}

pub fn export(args: &[&str]) -> i32 {
    if args.is_empty() {
        state::print_vars();
        return 0;
    }
    set_vars(args)
}

fn set_vars(args: &[&str]) -> i32 {
    let mut status = 0;
    for &a in args {
        match a.find('=') {
            Some(pos) => {
                let name = &a[..pos];
                let val = &a[pos + 1..];
                if let Err(e) = state::set(name, val) {
                    errln!("set: {}: {}", name, e);
                    status = 1;
                }
            }
            None => {
                errln!("set: expected NAME=VALUE, got '{}'", a);
                status = 2;
            }
        }
    }
    status
}

pub fn unset(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: unset <name>...");
        return 2;
    }
    for &a in args {
        state::unset(a);
    }
    0
}

pub fn about(_args: &[&str]) -> i32 {
    oprintln!("kOS experimental kernel, milestone 10");
    oprintln!("Rust no_std, x86 32-bit protected mode, multiboot1");
    oprintln!("PIC 8259, PIT 100 Hz, IRQ1 keyboard, paging (identity 64 MiB)");
    oprintln!("Heap allocator (2 MiB), ramfs (64 entries, dirs), scheduler with ring 3 tasks");
    oprintln!("User mode: GDT/TSS, int 0x80 syscalls, ELF32 loader, fork/exec/waitpid, signals");
    oprintln!("Network: e1000 (polling), Ethernet, ARP, IPv4, ICMP ping");
    oprintln!("Disk: ATA PIO (LBA28), FAT32 on /disk (read/write, LFN)");
    oprintln!("Shell: {} commands, quotes, pipes, > >> < redirection, aliases, env", commands::COMMANDS.len());
    0
}

pub fn help(args: &[&str]) -> i32 {
    commands::print_help(args)
}

pub fn clear(_args: &[&str]) -> i32 {
    console::clear();
    0
}

pub fn reboot(_args: &[&str]) -> i32 {
    oprintln!("Rebooting (ACPI reset)...");
    if crate::acpi::reboot() {
        // Если ACPI reset не сработал, пробуем классический порт 0xCF9.
        unsafe {
            outb(0xCF9, 0x06);
        }
    }
    crate::halt_loop();
}

pub fn shutdown(_args: &[&str]) -> i32 {
    oprintln!("Shutting down (ACPI)...");
    if !crate::acpi::poweroff() {
        oprintln!("ACPI: PM1_CNT/_S5 not available, trying legacy ports");
        unsafe {
            outw(0x604, 0x2000); // QEMU PIIX4 ACPI
            outw(0xB004, 0x2000); // Bochs
            outw(0x4004, 0x3400); // VirtualBox
        }
    }
    crate::halt_loop();
}

pub fn acpi(args: &[&str]) -> i32 {
    if args.first() == Some(&"reboot") {
        return reboot(&[]);
    }
    if args.first() == Some(&"poweroff") || args.first() == Some(&"shutdown") {
        return shutdown(&[]);
    }
    crate::acpi::print_info()
}

pub fn beep(args: &[&str]) -> i32 {
    let freq = if args.is_empty() {
        1000
    } else {
        match textutil::parse_i64(args[0]) {
            Some(v) => v.clamp(20, 20_000) as u32,
            None => {
                errln!("usage: beep [freq_hz] [ms]");
                return 2;
            }
        }
    };
    let ms = if args.len() < 2 {
        200
    } else {
        match textutil::parse_i64(args[1]) {
            Some(v) => v.clamp(10, 5000) as u32,
            None => {
                errln!("usage: beep [freq_hz] [ms]");
                return 2;
            }
        }
    };
    oprintln!("beep: {} Hz for {} ms (PC speaker)", freq, ms);
    pit::beep(freq, ms);
    0
}

pub fn fault(_args: &[&str]) -> i32 {
    oprintln!("Triggering divide-by-zero exception...");
    unsafe {
        core::arch::asm!("xor edx, edx; xor ecx, ecx; mov eax, 1; div ecx", options(nomem, nostack));
    }
    1
}

pub fn panic_cmd(_args: &[&str]) -> i32 {
    panic!("test panic from shell");
}

pub fn version(_args: &[&str]) -> i32 {
    oprintln!("kOS kernel 0.10 (milestone 10)");
    0
}

pub fn motd(_args: &[&str]) -> i32 {
    match ramfs::read_file("/etc/motd") {
        Some(data) => {
            out::write_bytes(data);
            if !data.ends_with(b"\n") {
                oprintln!();
            }
        }
        None => oprintln!("Welcome to kOS kernel milestone 10!"),
    }
    0
}

pub fn logo(_args: &[&str]) -> i32 {
    oprintln!("  _  __  ___  ___");
    oprintln!(" | |/ / / _ \\/ __|");
    oprintln!(" | ' < | (_) \\__ \\");
    oprintln!(" |_|\\_\\ \\___/|___/");
    oprintln!("  KipyatochekOS kernel");
    0
}

pub fn which(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: which <command>...");
        return 2;
    }
    let mut status = 0;
    for &a in args {
        if let Some(v) = state::alias_get(a) {
            oprintln!("{}: alias -> {}", a, v);
        } else if commands::find(a).is_some() {
            oprintln!("{}: builtin", a);
        } else {
            oprintln!("{}: not found", a);
            status = 1;
        }
    }
    status
}

pub fn man(args: &[&str]) -> i32 {
    commands::print_help(args)
}

pub fn id(_args: &[&str]) -> i32 {
    oprintln!("uid=0(root) gid=0(root) groups=0(root)");
    0
}

pub fn tty(_args: &[&str]) -> i32 {
    oprintln!("console (VGA + COM1)");
    0
}

pub fn sysinfo(_args: &[&str]) -> i32 {
    let ms = pit::uptime_ms();
    oprintln!("kOS 0.10 (milestone 10)");
    oprintln!("uptime: {}.{:02} s", ms / 1000, (ms % 1000) / 10);
    oprintln!(
        "RAM: {} MiB, heap: {} KiB used / {} KiB, ramfs: {} entries",
        memory::total_mb(),
        allocator::used_bytes() / 1024,
        allocator::total_bytes() / 1024,
        ramfs::entry_count()
    );
    oprintln!("tasks: 3 (shell, idle, demo), commands: {}", commands::COMMANDS.len());
    oprintln!("network: {} (e1000, IP 10.0.2.15/24, gw 10.0.2.2)", if crate::net::is_initialized() { "up" } else { "down" });
    if crate::fat32::is_mounted() {
        let f = crate::fat32::fs();
        oprintln!(
            "disk: FAT32 on /disk ({} MiB, label '{}')",
            f.volume_bytes() / (1024 * 1024),
            f.label_str()
        );
    } else {
        oprintln!("disk: no FAT32 mounted");
    }
    0
}

pub fn lscpu(_args: &[&str]) -> i32 {
    cpuid::print_info();
    0
}

const FORTUNES: [&str; 8] = [
    "Talk is cheap. Show me the code.",
    "Simplicity is the ultimate sophistication.",
    "Make it work, make it right, make it fast.",
    "A kernel is just a program that never gets to exit.",
    "There are two hard things in CS: cache invalidation and naming.",
    "Premature optimization is the root of all evil.",
    "Given enough eyeballs, all bugs are shallow.",
    "The best way to predict the future is to invent it.",
];

pub fn fortune(_args: &[&str]) -> i32 {
    let idx = (rng::next_u32() as usize) % FORTUNES.len();
    oprintln!("{}", FORTUNES[idx]);
    0
}

fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'A' => [0b01110, 0b10001, 0b11111, 0b10001, 0b10001],
        b'B' => [0b11110, 0b10001, 0b11110, 0b10001, 0b11110],
        b'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b01111],
        b'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b11110],
        b'E' => [0b11111, 0b10000, 0b11110, 0b10000, 0b11111],
        b'F' => [0b11111, 0b10000, 0b11110, 0b10000, 0b10000],
        b'G' => [0b01111, 0b10000, 0b10011, 0b10001, 0b01111],
        b'H' => [0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        b'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b11111],
        b'J' => [0b00111, 0b00010, 0b00010, 0b10010, 0b01100],
        b'K' => [0b10001, 0b10010, 0b11100, 0b10010, 0b10001],
        b'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        b'M' => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001],
        b'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001],
        b'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        b'P' => [0b11110, 0b10001, 0b11110, 0b10000, 0b10000],
        b'Q' => [0b01110, 0b10001, 0b10101, 0b10010, 0b01101],
        b'R' => [0b11110, 0b10001, 0b11110, 0b10010, 0b10001],
        b'S' => [0b01111, 0b10000, 0b01110, 0b00001, 0b11110],
        b'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100],
        b'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'V' => [0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        b'W' => [0b10001, 0b10001, 0b10101, 0b11011, 0b10001],
        b'X' => [0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        b'Y' => [0b10001, 0b01010, 0b00100, 0b00100, 0b00100],
        b'Z' => [0b11111, 0b00001, 0b00110, 0b01000, 0b11111],
        b'0' => [0b01110, 0b10011, 0b10101, 0b11001, 0b01110],
        b'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b01110],
        b'2' => [0b01110, 0b10001, 0b00110, 0b01000, 0b11111],
        b'3' => [0b11110, 0b00001, 0b01110, 0b00001, 0b11110],
        b'4' => [0b00010, 0b00110, 0b01010, 0b11111, 0b00010],
        b'5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b11110],
        b'6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b01110],
        b'7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000],
        b'8' => [0b01110, 0b10001, 0b01110, 0b10001, 0b01110],
        b'9' => [0b01110, 0b10001, 0b01111, 0b00001, 0b01110],
        b'!' => [0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        b'?' => [0b01110, 0b10001, 0b00110, 0b00000, 0b00100],
        _ => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
    }
}

pub fn banner(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: banner <text>");
        return 2;
    }
    let mut text = [0u8; 64];
    let mut n = 0usize;
    for &a in args {
        for b in a.bytes() {
            if n < text.len() {
                text[n] = b.to_ascii_uppercase();
                n += 1;
            }
        }
        if n < text.len() {
            text[n] = b' ';
            n += 1;
        }
    }
    for row in 0..5 {
        let mut line = [0u8; 128];
        let mut len = 0usize;
        for &c in &text[..n] {
            if c == b' ' {
                for _ in 0..3 {
                    if len < line.len() {
                        line[len] = b' ';
                        len += 1;
                    }
                }
                continue;
            }
            let g = glyph(c);
            for bit in (0..5).rev() {
                if len < line.len() {
                    line[len] = if g[row] & (1 << bit) != 0 { b'#' } else { b' ' };
                    len += 1;
                }
            }
            if len + 2 <= line.len() {
                line[len] = b' ';
                line[len + 1] = b' ';
                len += 2;
            }
        }
        let s = unsafe { core::str::from_utf8_unchecked(&line[..len]) };
        oprintln!("{}", s.trim_end());
    }
    oprintln!();
    0
}

pub fn cowsay(args: &[&str]) -> i32 {
    let mut text = [0u8; 256];
    let mut n = 0usize;
    for (i, &a) in args.iter().enumerate() {
        if i > 0 && n < text.len() {
            text[n] = b' ';
            n += 1;
        }
        for b in a.bytes() {
            if n < text.len() {
                text[n] = b;
                n += 1;
            }
        }
    }
    if n == 0 {
        let s = b"moo";
        text[..3].copy_from_slice(s);
        n = 3;
    }
    let mut lines: [(usize, usize); 8] = [(0, 0); 8];
    let mut nl = 0usize;
    let mut pos = 0usize;
    while pos < n && nl < lines.len() {
        let mut end = (pos + 60).min(n);
        if end < n {
            if let Some(sp) = text[pos..end].iter().rposition(|&b| b == b' ') {
                if sp > 0 {
                    end = pos + sp;
                }
            }
        }
        lines[nl] = (pos, end - pos);
        nl += 1;
        pos = end;
        while pos < n && text[pos] == b' ' {
            pos += 1;
        }
    }
    let mut width = 0usize;
    for &(_s, l) in &lines[..nl] {
        if l > width {
            width = l;
        }
    }
    oprint!(" ");
    for _ in 0..width + 2 {
        oprint!("_");
    }
    oprintln!();
    for (i, &(s, l)) in lines[..nl].iter().enumerate() {
        let (left, right) = if nl == 1 {
            ('<', '>')
        } else if i == 0 {
            ('/', '\\')
        } else if i + 1 == nl {
            ('\\', '/')
        } else {
            ('|', '|')
        };
        oprint!("{} ", left);
        out::write_bytes(&text[s..s + l]);
        for _ in l..width {
            oprint!(" ");
        }
        oprintln!(" {}", right);
    }
    oprint!(" ");
    for _ in 0..width + 2 {
        oprint!("-");
    }
    oprintln!();
    oprintln!("        \\   ^__^");
    oprintln!("         \\  (oo)\\_______");
    oprintln!("            (__)\\       )\\/\\");
    oprintln!("                ||----w |");
    oprintln!("                ||     ||");
    0
}

pub fn coffee(_args: &[&str]) -> i32 {
    oprintln!("      ( (");
    oprintln!("       ) )");
    oprintln!("    ........");
    oprintln!("    |      |]");
    oprintln!("    \\      /");
    oprintln!("     `----'");
    oprintln!("  kOS coffee: compiling...");
    0
}


pub fn layout(args: &[&str]) -> i32 {
    if args.is_empty() {
        oprintln!(
            "keyboard layout: {} (caps lock {})",
            keyboard::layout_name(),
            if keyboard::caps_on() { "on" } else { "off" }
        );
        return 0;
    }
    if args.len() > 1 {
        errln!("usage: layout [en|ru|toggle]");
        return 2;
    }
    match args[0] {
        "en" => keyboard::set_layout_ru(false),
        "ru" => keyboard::set_layout_ru(true),
        "toggle" => {
            keyboard::toggle_layout();
        }
        _ => {
            errln!("layout: unknown '{}' (use en, ru, toggle)", args[0]);
            return 2;
        }
    }
    oprintln!("keyboard layout: {}", keyboard::layout_name());
    0
}

pub fn gfx_cmd(args: &[&str]) -> i32 {
    match args.first().copied() {
        None | Some("on") | Some("desktop") => {
            if crate::gfx::is_active() {
                oprintln!("gfx: already in graphics mode (1024x768x32)");
                0
            } else if crate::gfx::switch_to_graphics() {
                oprintln!("gfx: graphics mode 1024x768x32 (F1 or 'text' to return to VGA text)");
                0
            } else {
                errln!("gfx: VBE linear framebuffer unavailable");
                1
            }
        }
        Some("off") | Some("text") => {
            if crate::gfx::is_active() {
                crate::gfx::switch_to_text();
                oprintln!("gfx: switched to VGA text mode ('gfx' to return)");
                0
            } else {
                oprintln!("gfx: already in VGA text mode");
                0
            }
        }
        Some("status") | Some("-i") => {
            crate::gfx::print_status();
            0
        }
        _ => {
            errln!("usage: gfx [on|off|status]");
            2
        }
    }
}

pub fn text_cmd(_args: &[&str]) -> i32 {
    if crate::gfx::is_active() {
        crate::gfx::switch_to_text();
        oprintln!("text: switched to VGA text mode ('gfx' to return)");
    } else {
        oprintln!("text: already in VGA text mode");
    }
    0
}
