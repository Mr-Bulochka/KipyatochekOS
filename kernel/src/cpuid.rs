// Информация о процессоре через инструкцию CPUID.

use crate::oprintln;
use core::arch::x86::__cpuid;

fn bytes_to_str(bytes: &[u8]) -> &str {
    let mut len = bytes.len();
    while len > 0 && (bytes[len - 1] == 0 || bytes[len - 1] == b' ') {
        len -= 1;
    }
    let mut start = 0;
    while start < len && bytes[start] == b' ' {
        start += 1;
    }
    unsafe { core::str::from_utf8_unchecked(&bytes[start..len]) }
}

pub fn print_info() {
    let leaf0 = __cpuid(0);
    let mut vendor = [0u8; 12];
    vendor[0..4].copy_from_slice(&leaf0.ebx.to_le_bytes());
    vendor[4..8].copy_from_slice(&leaf0.edx.to_le_bytes());
    vendor[8..12].copy_from_slice(&leaf0.ecx.to_le_bytes());

    let leaf1 = __cpuid(1);
    let eax = leaf1.eax;
    let base_family = (eax >> 8) & 0xF;
    let family = if base_family == 0xF {
        base_family + ((eax >> 20) & 0xFF)
    } else {
        base_family
    };
    let base_model = (eax >> 4) & 0xF;
    let model = if base_family == 0x6 || base_family == 0xF {
        base_model + (((eax >> 16) & 0xF) << 4)
    } else {
        base_model
    };
    let stepping = eax & 0xF;

    oprintln!("CPUID vendor: {}", bytes_to_str(&vendor));
    oprintln!("CPUID family={} model={} stepping={}", family, model, stepping);

    let max_ext = __cpuid(0x8000_0000).eax;
    if max_ext >= 0x8000_0004 {
        let mut brand = [0u8; 48];
        for i in 0..3 {
            let r = __cpuid(0x8000_0002 + i);
            let off = i as usize * 16;
            brand[off..off + 4].copy_from_slice(&r.eax.to_le_bytes());
            brand[off + 4..off + 8].copy_from_slice(&r.ebx.to_le_bytes());
            brand[off + 8..off + 12].copy_from_slice(&r.ecx.to_le_bytes());
            brand[off + 12..off + 16].copy_from_slice(&r.edx.to_le_bytes());
        }
        oprintln!("CPUID brand: {}", bytes_to_str(&brand));
    } else {
        oprintln!("CPUID brand: (not provided)");
    }

    let mut features = [0u8; 64];
    let mut n = 0;
    let names: [(u32, &str); 8] = [
        (0, "FPU"),
        (4, "TSC"),
        (5, "MSR"),
        (6, "PAE"),
        (8, "CX8"),
        (15, "CMOV"),
        (24, "FXSR"),
        (25, "SSE"),
    ];
    for (bit, name) in names {
        if leaf1.edx & (1 << bit) != 0 {
            for b in name.bytes() {
                if n < features.len() {
                    features[n] = b;
                    n += 1;
                }
            }
            if n < features.len() {
                features[n] = b' ';
                n += 1;
            }
        }
    }
    oprintln!("CPUID features: {}", bytes_to_str(&features[..n]));
}
