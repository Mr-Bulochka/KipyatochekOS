// Простой генератор псевдослучайных чисел (xorshift64*).
// Начальное зерно берётся из тиков PIT, RTC и счётчика вызовов.

use crate::rtc;

static mut STATE: u64 = 0;
static mut SEEDED: bool = false;

fn seed() -> u64 {
    let t = crate::pit::ticks() as u64;
    let dt = rtc::read();
    let r = ((dt.second as u64) << 40)
        ^ ((dt.minute as u64) << 32)
        ^ ((dt.hour as u64) << 24)
        ^ ((dt.day as u64) << 16)
        ^ ((dt.month as u64) << 8)
        ^ (dt.year as u64);
    let mut s = t.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ r.rotate_left(17);
    if s == 0 {
        s = 0x9E37_79B9_7F4A_7C15;
    }
    s
}

pub fn next_u64() -> u64 {
    unsafe {
        let state = &mut *core::ptr::addr_of_mut!(STATE);
        let seeded = &mut *core::ptr::addr_of_mut!(SEEDED);
        if !*seeded || *state == 0 {
            *state = seed();
            *seeded = true;
        }
        let mut x = *state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

pub fn next_u32() -> u32 {
    (next_u64() >> 32) as u32
}
