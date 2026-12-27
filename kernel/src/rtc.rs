// Чтение даты и времени из часов реального времени (CMOS RTC, порты 0x70/0x71).

use crate::io::{inb, outb};

pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

fn read_reg(reg: u8) -> u8 {
    unsafe {
        outb(0x70, reg);
        inb(0x71)
    }
}

fn bcd_to_bin(v: u8) -> u8 {
    (v & 0x0F) + ((v >> 4) * 10)
}

pub fn read() -> DateTime {
    // Ждём, пока RTC не обновляет регистры (бит UIP в регистре A).
    for _ in 0..1_000_000 {
        if read_reg(0x0A) & 0x80 == 0 {
            break;
        }
    }

    let mut second = read_reg(0x00);
    let mut minute = read_reg(0x02);
    let mut hour = read_reg(0x04);
    let mut day = read_reg(0x07);
    let mut month = read_reg(0x08);
    let mut year = read_reg(0x09);
    let century = read_reg(0x32);
    let reg_b = read_reg(0x0B);

    let binary = reg_b & 0x04 != 0;
    let is_24h = reg_b & 0x02 != 0;

    if !binary {
        second = bcd_to_bin(second);
        minute = bcd_to_bin(minute);
        hour = bcd_to_bin(hour & 0x7F);
        day = bcd_to_bin(day);
        month = bcd_to_bin(month);
        year = bcd_to_bin(year);
    }

    if !is_24h {
        let pm = hour & 0x80 != 0;
        let h = hour & 0x7F;
        hour = match (pm, h) {
            (true, 12) => 12,
            (true, h) => h + 12,
            (false, 12) => 0,
            (false, h) => h,
        };
    }

    let full_year = if century >= 19 && century <= 21 {
        (century as u16) * 100 + year as u16
    } else {
        2000 + year as u16
    };

    DateTime {
        year: full_year,
        month,
        day,
        hour,
        minute,
        second,
    }
}
