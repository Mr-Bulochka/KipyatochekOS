use crate::io::{outb, outw};
use crate::{cpuid, kprintln, keyboard, memory, pit, ramfs, rtc, sched};
use crate::{allocator, console};

const MAX_LINE: usize = 128;
const HISTORY_LEN: usize = 8;

static mut LINE: [u8; MAX_LINE] = [0; MAX_LINE];
static mut LEN: usize = 0;
static mut HISTORY: [[u8; MAX_LINE]; HISTORY_LEN] = [[0; MAX_LINE]; HISTORY_LEN];
static mut HIST_COUNT: usize = 0;
static mut HIST_NEXT: usize = 0;

fn prompt() {
    console::write_str("> ");
}

pub fn run() -> ! {
    kprintln!();
    kprintln!("kOS experimental kernel (Rust) - milestone 2");
    kprintln!("PIC + PIT 100 Hz + IRQ1 keyboard + paging + heap + ramfs + scheduler");
    kprintln!("Type 'help' for commands.");
    kprintln!();
    prompt();

    loop {
        while let Some(c) = keyboard::pop_char() {
            handle(c);
        }
        sched::yield_now();
    }
}

fn handle(c: u8) {
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let len = &mut *core::ptr::addr_of_mut!(LEN);

        match c {
            b'\n' | b'\r' => {
                console::write_str("\n");
                line[*len] = 0;
                let text = core::str::from_utf8_unchecked(&line[..*len]);
                execute(text);
                *len = 0;
                prompt();
            }
            0x08 => {
                if *len > 0 {
                    *len -= 1;
                    console::write_str("\x08 \x08");
                }
            }
            0x1B => {}
            0x20..=0x7E => {
                if *len < MAX_LINE - 1 {
                    line[*len] = c;
                    *len += 1;
                    console::write_str(core::str::from_utf8_unchecked(&[c]));
                }
            }
            _ => {}
        }
    }
}

fn remember(line: &str) {
    unsafe {
        let history = &mut *core::ptr::addr_of_mut!(HISTORY);
        let count = &mut *core::ptr::addr_of_mut!(HIST_COUNT);
        let next = &mut *core::ptr::addr_of_mut!(HIST_NEXT);
        let bytes = line.as_bytes();
        let n = bytes.len().min(MAX_LINE - 1);
        history[*next][..n].copy_from_slice(&bytes[..n]);
        history[*next][n] = 0;
        *next = (*next + 1) % HISTORY_LEN;
        if *count < HISTORY_LEN {
            *count += 1;
        }
    }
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

fn split_first(s: &str) -> (&str, &str) {
    match s.find(' ') {
        Some(pos) => (&s[..pos], s[pos + 1..].trim()),
        None => (s, ""),
    }
}

fn execute(line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    remember(line);

    let (cmd, rest) = split_first(line);

    match cmd {
        "help" => {
            kprintln!("Available commands:");
            kprintln!("  help                  - show this help");
            kprintln!("  clear                 - clear the screen");
            kprintln!("  echo <text>           - print text");
            kprintln!("  about                 - kernel information");
            kprintln!("  reboot                - reboot the machine");
            kprintln!("  shutdown              - power off (ACPI port)");
            kprintln!("  uptime                - time since boot");
            kprintln!("  ticks                 - PIT timer ticks");
            kprintln!("  mem                   - RAM and heap usage");
            kprintln!("  color <fg> <bg>       - set VGA colors (0-15 or names)");
            kprintln!("  cpuid                 - CPU vendor/model/features");
            kprintln!("  ps                    - list scheduler tasks");
            kprintln!("  sleep <ms>            - sleep using PIT timer");
            kprintln!("  beep [freq] [ms]      - PC speaker beep");
            kprintln!("  history               - last commands");
            kprintln!("  date                  - CMOS RTC date/time");
            kprintln!("  ls                    - list ramfs files");
            kprintln!("  cat <file>            - print file");
            kprintln!("  write <file> <text>   - create/overwrite file");
            kprintln!("  rm <file>             - delete file");
            kprintln!("  fault                 - test CPU exception handler");
            kprintln!("  panic                 - test kernel panic handler");
        }
        "clear" => {
            console::clear();
        }
        "echo" => {
            kprintln!("{}", rest);
        }
        "about" => {
            kprintln!("kOS experimental kernel, milestone 2");
            kprintln!("Rust no_std, x86 32-bit protected mode, multiboot1");
            kprintln!("PIC 8259 remapped, PIT 100 Hz, IRQ1 keyboard, paging (identity 64 MiB)");
            kprintln!("Heap allocator (1 MiB), ramfs, cooperative scheduler (shell/idle/demo)");
        }
        "fault" => {
            kprintln!("Triggering divide-by-zero exception...");
            unsafe {
                core::arch::asm!("xor edx, edx; xor ecx, ecx; mov eax, 1; div ecx", options(nomem, nostack));
            }
        }
        "panic" => {
            panic!("test panic from shell");
        }
        "reboot" => {
            kprintln!("Rebooting...");
            unsafe {
                outb(0xCF9, 0x06);
            }
            crate::halt_loop();
        }
        "shutdown" => {
            kprintln!("Shutting down (ACPI)...");
            unsafe {
                outw(0x604, 0x2000); // QEMU PIIX4 ACPI
                outw(0xB004, 0x2000); // Bochs
                outw(0x4004, 0x3400); // VirtualBox
            }
            crate::halt_loop();
        }
        "uptime" => {
            let ms = pit::uptime_ms();
            kprintln!(
                "uptime: {}.{:02} s ({} ticks at {} Hz)",
                ms / 1000,
                (ms % 1000) / 10,
                pit::ticks(),
                pit::TICK_HZ
            );
        }
        "ticks" => {
            kprintln!(
                "ticks: {} (PIT {} Hz, uptime {} ms)",
                pit::ticks(),
                pit::TICK_HZ,
                pit::uptime_ms()
            );
        }
        "mem" => {
            let total_kb = memory::total_kb();
            kprintln!(
                "RAM total: {} MiB ({} KiB, from multiboot)",
                memory::total_mb(),
                total_kb
            );
            kprintln!(
                "paging: {} (identity map 0..{} MiB, 4 KiB pages)",
                if memory::paging_enabled() { "enabled" } else { "disabled" },
                memory::mapped_mb()
            );
            let total = allocator::total_bytes();
            let used = allocator::used_bytes();
            let free = allocator::free_bytes();
            kprintln!(
                "heap: {} KiB total, {} bytes used, {} bytes free ({}%)",
                total / 1024,
                used,
                free,
                if total > 0 { used * 100 / total } else { 0 }
            );
            kprintln!("ramfs: {} file(s)", ramfs::file_count());
        }
        "color" => {
            let (fg_s, bg_s) = split_first(rest);
            if fg_s.is_empty() || bg_s.is_empty() {
                let c = console::vga().color();
                kprintln!("current colors: fg={} bg={}", c & 0x0F, c >> 4);
                kprintln!("usage: color <fg> <bg>  (0-15 or black/blue/green/cyan/red/magenta/brown/lightgray/darkgray/lightblue/lightgreen/lightcyan/lightred/pink/yellow/white)");
            } else {
                match (parse_color(fg_s), parse_color(bg_s)) {
                    (Some(fg), Some(bg)) => {
                        console::vga().set_color(fg, bg);
                        kprintln!("colors set: fg={} bg={}", fg, bg);
                    }
                    _ => kprintln!("bad color; use 0-15 or a color name"),
                }
            }
        }
        "cpuid" => {
            cpuid::print_info();
        }
        "ps" => {
            sched::print_tasks();
        }
        "sleep" => {
            match rest.parse::<u32>() {
                Ok(ms) => {
                    let ms = ms.min(60_000);
                    pit::sleep_ms(ms);
                    kprintln!("slept {} ms", ms);
                }
                Err(_) => kprintln!("usage: sleep <ms>"),
            }
        }
        "beep" => {
            let (freq_s, ms_s) = split_first(rest);
            let freq = if freq_s.is_empty() {
                1000
            } else {
                match freq_s.parse::<u32>() {
                    Ok(v) => v.clamp(20, 20_000),
                    Err(_) => {
                        kprintln!("usage: beep [freq_hz] [ms]");
                        return;
                    }
                }
            };
            let ms = if ms_s.is_empty() {
                200
            } else {
                match ms_s.parse::<u32>() {
                    Ok(v) => v.clamp(10, 5000),
                    Err(_) => {
                        kprintln!("usage: beep [freq_hz] [ms]");
                        return;
                    }
                }
            };
            kprintln!("beep: {} Hz for {} ms (PC speaker)", freq, ms);
            pit::beep(freq, ms);
        }
        "history" => {
            unsafe {
                let history = &*core::ptr::addr_of!(HISTORY);
                let count = *core::ptr::addr_of!(HIST_COUNT);
                let next = *core::ptr::addr_of!(HIST_NEXT);
                let start = if count < HISTORY_LEN { 0 } else { next };
                for i in 0..count {
                    let idx = (start + i) % HISTORY_LEN;
                    let entry = &history[idx];
                    let len = entry.iter().position(|&b| b == 0).unwrap_or(MAX_LINE);
                    let text = core::str::from_utf8_unchecked(&entry[..len]);
                    kprintln!("  {}: {}", i + 1, text);
                }
                if count == 0 {
                    kprintln!("(history is empty)");
                }
            }
        }
        "date" => {
            let dt = rtc::read();
            kprintln!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} (CMOS RTC, UTC)",
                dt.year,
                dt.month,
                dt.day,
                dt.hour,
                dt.minute,
                dt.second
            );
        }
        "ls" => {
            let files = ramfs::list();
            let mut any = false;
            for f in files {
                if f.used {
                    kprintln!("  {:<24} {} bytes", f.name_str(), f.len);
                    any = true;
                }
            }
            if !any {
                kprintln!("(ramfs is empty)");
            }
        }
        "cat" => {
            if rest.is_empty() {
                kprintln!("usage: cat <file>");
                return;
            }
            match ramfs::read_file(rest) {
                Some(data) => match core::str::from_utf8(data) {
                    Ok(text) => {
                        console::write_str(text);
                        if !text.ends_with('\n') {
                            kprintln!();
                        }
                    }
                    Err(_) => kprintln!("(binary file, {} bytes)", data.len()),
                },
                None => kprintln!("cat: {}: no such file", rest),
            }
        }
        "write" => {
            let (name, text) = split_first(rest);
            if name.is_empty() {
                kprintln!("usage: write <file> <text>");
                return;
            }
            match ramfs::write_file(name, text.as_bytes()) {
                Ok(()) => kprintln!("wrote {} bytes to {}", text.len(), name),
                Err(e) => kprintln!("write: {}", e),
            }
        }
        "rm" => {
            if rest.is_empty() {
                kprintln!("usage: rm <file>");
                return;
            }
            if ramfs::remove(rest) {
                kprintln!("removed {}", rest);
            } else {
                kprintln!("rm: {}: no such file", rest);
            }
        }
        _ => {
            kprintln!("Unknown command: '{}'. Type 'help'.", cmd);
        }
    }
}
