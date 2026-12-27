use crate::io::outb;
use crate::{kprintln, keyboard};

const MAX_LINE: usize = 128;

static mut LINE: [u8; MAX_LINE] = [0; MAX_LINE];
static mut LEN: usize = 0;

fn prompt() {
    crate::console::write_str("> ");
}

pub fn run() -> ! {
    kprintln!();
    kprintln!("kOS experimental kernel (Rust) - milestone 1");
    kprintln!("VGA text mode + COM1 serial + PS/2 keyboard");
    kprintln!("Type 'help' for commands.");
    kprintln!();
    prompt();

    loop {
        if let Some(c) = keyboard::read_char() {
            handle(c);
        }
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
}

fn handle(c: u8) {
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let len = &mut *core::ptr::addr_of_mut!(LEN);

        match c {
            b'\n' | b'\r' => {
                crate::console::write_str("\n");
                line[*len] = 0;
                let text = core::str::from_utf8_unchecked(&line[..*len]);
                execute(text);
                *len = 0;
                prompt();
            }
            0x08 => {
                if *len > 0 {
                    *len -= 1;
                    crate::console::write_str("\x08 \x08");
                }
            }
            0x1B => {}
            0x20..=0x7E => {
                if *len < MAX_LINE - 1 {
                    line[*len] = c;
                    *len += 1;
                    crate::console::write_str(core::str::from_utf8_unchecked(&[c]));
                }
            }
            _ => {}
        }
    }
}

fn execute(line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }

    let (cmd, rest) = match line.find(' ') {
        Some(pos) => (&line[..pos], line[pos + 1..].trim()),
        None => (line, ""),
    };

    match cmd {
        "help" => {
            kprintln!("Available commands:");
            kprintln!("  help          - show this help");
            kprintln!("  clear         - clear the screen");
            kprintln!("  echo <text>   - print text");
            kprintln!("  about         - kernel information");
            kprintln!("  reboot        - reboot the machine");
            kprintln!("  fault         - test CPU exception handler (divide by zero)");
            kprintln!("  panic         - test kernel panic handler");
        }
        "clear" => {
            crate::console::clear();
        }
        "echo" => {
            kprintln!("{}", rest);
        }
        "about" => {
            kprintln!("kOS experimental kernel, milestone 1");
            kprintln!("Rust no_std, x86 32-bit protected mode, multiboot1");
            kprintln!("VGA text mode 80x25 + COM1 serial + PS/2 keyboard (polling)");
            kprintln!("No interrupts, no paging, no scheduler, no filesystem yet.");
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
        _ => {
            kprintln!("Unknown command: '{}'. Type 'help'.", cmd);
        }
    }
}
