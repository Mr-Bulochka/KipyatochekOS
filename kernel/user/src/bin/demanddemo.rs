// demanddemo: проверяет demand-zero для mmap/brk и CoW при fork:
// 64 страницы mmap не выделяются, пока в них не пишут/не читают.
#![no_std]
#![no_main]

use kos_user::*;

const PAGE: u32 = 4096;
const PAGES: u32 = 64;

fn r32(p: *const u32) -> u32 {
    unsafe { core::ptr::read_volatile(p) }
}

fn w32(p: *mut u32, v: u32) {
    unsafe { core::ptr::write_volatile(p, v) }
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("demanddemo: pid=");
    print_i32(getpid());
    print(" starting demand paging test\n");
    let m = mmap(0, PAGES * PAGE, PROT_READ | PROT_WRITE, 0);
    if m < 0 {
        print("demanddemo: mmap failed\n");
        exit(1);
    }
    let base = m as u32;
    print("demanddemo: mmap 64 pages at ");
    print_hex(base);
    print(" (no pages touched yet)\n");

    // Трогаем только страницы 0 и 63.
    w32(base as *mut u32, 0x1234_5678);
    w32((base + 63 * PAGE) as *mut u32, 0x8765_4321);
    // Нетронутая страница 32 должна читаться как ноль (demand-zero).
    let mid = r32((base + 32 * PAGE) as *const u32);
    print("demanddemo: page0=");
    print_hex(r32(base as *const u32));
    print(" page63=");
    print_hex(r32((base + 63 * PAGE) as *const u32));
    print(" untouched32=");
    print_hex(mid);
    print("\n");
    if r32(base as *const u32) != 0x1234_5678
        || r32((base + 63 * PAGE) as *const u32) != 0x8765_4321
        || mid != 0
    {
        print("demanddemo: rw FAIL\n");
        exit(2);
    }

    // fork: страница 0 уже выделена -> CoW; страницы 40/41 ещё demand-заготовки.
    let pid = fork();
    if pid < 0 {
        exit(3);
    }
    if pid == 0 {
        let v = r32(base as *const u32);
        w32(base as *mut u32, 0xCAFE_BABE); // CoW break
        w32((base + 40 * PAGE) as *mut u32, 0x5555_AAAA); // demand fault в ребёнке
        let ok = v == 0x1234_5678
            && r32(base as *const u32) == 0xCAFE_BABE
            && r32((base + 40 * PAGE) as *const u32) == 0x5555_AAAA;
        print("demanddemo: child ok=");
        print_i32(if ok { 1 } else { 0 });
        print("\n");
        exit(if ok { 9 } else { 90 });
    }
    let mut st: i32 = 0;
    let r = waitpid(pid, &mut st, 0);
    let okc = r == pid && wifexited(st) && wexitstatus(st) == 9;
    print("demanddemo: child status=");
    print_hex(st as u32);
    print(" ok=");
    print_i32(if okc { 1 } else { 0 });
    print("\n");
    if !okc {
        exit(4);
    }
    // Родитель: page0 не изменилась (CoW), page40 всё ещё ноль (ребёнок получил свою).
    let p0 = r32(base as *const u32);
    let p40 = r32((base + 40 * PAGE) as *const u32);
    w32((base + 41 * PAGE) as *mut u32, 0x7777_BBBB);
    let p41 = r32((base + 41 * PAGE) as *const u32);
    print("demanddemo: parent page0=");
    print_hex(p0);
    print(" page40=");
    print_hex(p40);
    print(" page41=");
    print_hex(p41);
    print("\n");
    if p0 != 0x1234_5678 || p40 != 0 || p41 != 0x7777_BBBB {
        print("demanddemo: parent FAIL\n");
        exit(5);
    }
    if munmap(base, PAGES * PAGE) != 0 {
        print("demanddemo: munmap FAIL\n");
        exit(6);
    }

    // brk тоже ленивый.
    let b = brk(0);
    let b2 = brk(b + 3 * PAGE);
    if b2 != b + 3 * PAGE {
        print("demanddemo: brk FAIL\n");
        exit(7);
    }
    w32(b as *mut u32, 0xAAAA_0001);
    w32((b + 2 * PAGE) as *mut u32, 0xAAAA_0002);
    let bmid = r32((b + PAGE) as *const u32);
    print("demanddemo: brk first=");
    print_hex(r32(b as *const u32));
    print(" middle=");
    print_hex(bmid);
    print(" last=");
    print_hex(r32((b + 2 * PAGE) as *const u32));
    print("\n");
    if r32(b as *const u32) != 0xAAAA_0001
        || bmid != 0
        || r32((b + 2 * PAGE) as *const u32) != 0xAAAA_0002
    {
        exit(8);
    }
    brk(b);
    print("demanddemo: done\n");
    exit(0);
}
