use crate::io::{inb, outb};
use core::sync::atomic::{AtomicU32, Ordering};

// Частота PIT: 1 193 182 Гц. Делитель для 100 Гц = 11932.
const PIT_FREQ: u32 = 1_193_182;
pub const TICK_HZ: u32 = 100;

static TICKS: AtomicU32 = AtomicU32::new(0);

/// Инициализирует канал 0 PIT в режиме 3 (генератор меандра), 100 Гц.
pub fn init() {
    let divisor = (PIT_FREQ / TICK_HZ) as u16;
    unsafe {
        outb(0x43, 0x36); // канал 0, доступ lo/hi, режим 3, двоичный
        outb(0x40, (divisor & 0xFF) as u8);
        outb(0x40, (divisor >> 8) as u8);
    }
}

/// Вызывается из обработчика IRQ0.
pub fn on_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

pub fn ticks() -> u32 {
    TICKS.load(Ordering::Relaxed)
}

/// Время работы в миллисекундах (тики * 10).
pub fn uptime_ms() -> u32 {
    ticks().wrapping_mul(1000 / TICK_HZ)
}

/// Ждёт указанное число миллисекунд, отдавая управление планировщику.
pub fn sleep_ms(ms: u32) {
    let start = ticks();
    let need = (ms + (1000 / TICK_HZ) - 1) / (1000 / TICK_HZ);
    while ticks().wrapping_sub(start) < need {
        crate::sched::yield_now();
    }
}

/// Короткий звук через PC speaker (канал 2 PIT).
pub fn beep(freq: u32, ms: u32) {
    if freq == 0 {
        return;
    }
    let divisor = (PIT_FREQ / freq) as u16;
    unsafe {
        // Канал 2, режим 3.
        outb(0x43, 0xB6);
        outb(0x42, (divisor & 0xFF) as u8);
        outb(0x42, (divisor >> 8) as u8);
        // Включаем динамик: биты 0 и 1 порта 0x61.
        let port = inb(0x61);
        outb(0x61, port | 0x03);
    }
    sleep_ms(ms);
    unsafe {
        let port = inb(0x61);
        outb(0x61, port & !0x03);
    }
}
