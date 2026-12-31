use crate::io::{inb, io_wait, outb};

// Порты ведущего и ведомого контроллеров прерываний 8259.
const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;

/// Перенастраивает PIC: IRQ0..7 -> векторы 32..39, IRQ8..15 -> 40..47.
/// Без этого IRQ0 (таймер) совпадал бы с исключением #DE (вектор 0).
pub fn remap() {
    unsafe {
        outb(PIC1_CMD, 0x11);
        io_wait();
        outb(PIC2_CMD, 0x11);
        io_wait();

        // Смещения векторов.
        outb(PIC1_DATA, 0x20);
        io_wait();
        outb(PIC2_DATA, 0x28);
        io_wait();

        // Каскад: IRQ2 ведущего соединён с ведомым.
        outb(PIC1_DATA, 0x04);
        io_wait();
        outb(PIC2_DATA, 0x02);
        io_wait();

        // Режим 8086.
        outb(PIC1_DATA, 0x01);
        io_wait();
        outb(PIC2_DATA, 0x01);
        io_wait();

        // Разрешаем только IRQ0 (таймер) и IRQ1 (клавиатура).
        outb(PIC1_DATA, 0xFC);
        outb(PIC2_DATA, 0xFF);
    }
}

/// Разрешает линию IRQ (снимает бит маски) в ведущем/ведомом PIC.
pub fn unmask(irq: u8) {
    unsafe {
        if irq < 8 {
            let m = inb(PIC1_DATA);
            outb(PIC1_DATA, m & !(1u8 << irq));
        } else if irq < 16 {
            let m = inb(PIC2_DATA);
            outb(PIC2_DATA, m & !(1u8 << (irq - 8)));
        }
    }
}

/// Сообщает контроллеру об окончании обработки прерывания.
pub fn send_eoi(irq: u8) {
    unsafe {
        if irq >= 8 {
            outb(PIC2_CMD, 0x20);
        }
        outb(PIC1_CMD, 0x20);
    }
}

/// Маска прерываний (для отладки/будущих драйверов).
#[allow(dead_code)]
pub fn irq_mask() -> u16 {
    unsafe { inb(PIC1_DATA) as u16 | ((inb(PIC2_DATA) as u16) << 8) }
}
