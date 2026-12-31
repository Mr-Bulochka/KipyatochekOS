// protdemo: проверяет mprotect (READ/WRITE/NONE), защиту от записи в ring 3
// и взаимодействие mprotect с copy-on-write при fork.
#![no_std]
#![no_main]

use kos_user::*;

const PAGE: u32 = 4096;

fn r32(p: *const u32) -> u32 {
    unsafe { core::ptr::read_volatile(p) }
}

fn w32(p: *mut u32, v: u32) {
    unsafe { core::ptr::write_volatile(p, v) }
}

fn wait_status(pid: i32) -> i32 {
    let mut st: i32 = 0;
    let r = waitpid(pid, &mut st, 0);
    if r != pid {
        return -1;
    }
    st
}

fn killed_by_pf(st: i32) -> bool {
    // handle_user_exception завершает процесс с кодом 128 + 14 = 142.
    wifexited(st) && wexitstatus(st) == 142
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("protdemo: pid=");
    print_i32(getpid());
    print(" starting mprotect test\n");
    let m = mmap(0, 3 * PAGE, PROT_READ | PROT_WRITE, 0);
    if m < 0 {
        print("protdemo: mmap failed\n");
        exit(1);
    }
    let base = m as u32;
    // Demand paging: страницы ещё не выделены, запись их материализует.
    w32(base as *mut u32, 0x1111_0001);
    w32((base + PAGE) as *mut u32, 0x1111_0002);
    w32((base + 2 * PAGE) as *mut u32, 0x1111_0003);

    // Ошибки аргументов.
    let e1 = mprotect(base + 1, PAGE, PROT_READ);
    let e2 = mprotect(0x1000_0000, PAGE, PROT_READ);
    let e3 = mprotect(base, 0, PROT_READ);
    print("protdemo: bad args unaligned=");
    print_i32(e1);
    print(" unmapped=");
    print_i32(e2);
    print(" len0=");
    print_i32(e3);
    print("\n");
    if e1 != -1 || e2 != -1 || e3 != 0 {
        print("protdemo: bad args FAIL\n");
        exit(2);
    }

    // Только первая страница read-only; вторая остаётся доступной для записи.
    let r = mprotect(base, PAGE, PROT_READ);
    print("protdemo: mprotect(page0, READ)=");
    print_i32(r);
    print("\n");
    if r != 0 {
        exit(3);
    }
    w32((base + PAGE) as *mut u32, 0x2222_0002);
    if r32((base + PAGE) as *const u32) != 0x2222_0002 {
        print("protdemo: page1 write FAIL\n");
        exit(4);
    }

    // Ребёнок пишет в read-only страницу -> #PF, процесс завершается с кодом 142.
    let pid = fork();
    if pid < 0 {
        exit(5);
    }
    if pid == 0 {
        print("protdemo: child1 writes read-only page...\n");
        w32(base as *mut u32, 0xDEAD_0001);
        print("protdemo: child1 UNEXPECTEDLY SURVIVED\n");
        exit(99);
    }
    let st = wait_status(pid);
    let ok = killed_by_pf(st);
    print("protdemo: child1 status=");
    print_hex(st as u32);
    print(" killed_by_pf=");
    print_i32(if ok { 1 } else { 0 });
    print("\n");
    if !ok {
        print("protdemo: child1 protection FAIL\n");
        exit(6);
    }

    // Возвращаем запись и проверяем.
    let r = mprotect(base, 3 * PAGE, PROT_READ | PROT_WRITE);
    print("protdemo: mprotect(all, RW)=");
    print_i32(r);
    print("\n");
    if r != 0 {
        exit(7);
    }
    w32(base as *mut u32, 0x3333_0001);
    if r32(base as *const u32) != 0x3333_0001 {
        print("protdemo: restore write FAIL\n");
        exit(8);
    }

    // PROT_NONE: ядро не должно принимать буфер в write(), ring 3 не может читать.
    let r = mprotect(base, PAGE, PROT_NONE);
    print("protdemo: mprotect(page0, NONE)=");
    print_i32(r);
    print("\n");
    if r != 0 {
        exit(9);
    }
    let slice = unsafe { core::slice::from_raw_parts(base as *const u8, 4) };
    let wr = write(1, slice);
    print("protdemo: write(PROT_NONE)=");
    print_i32(wr);
    print("\n");
    if wr != -1 {
        print("protdemo: kernel write check FAIL\n");
        exit(10);
    }
    let pid = fork();
    if pid < 0 {
        exit(11);
    }
    if pid == 0 {
        let _ = r32(base as *const u32);
        print("protdemo: child2 UNEXPECTEDLY SURVIVED\n");
        exit(98);
    }
    let st = wait_status(pid);
    let ok = killed_by_pf(st);
    print("protdemo: child2(NONE) status=");
    print_hex(st as u32);
    print(" killed_by_pf=");
    print_i32(if ok { 1 } else { 0 });
    print("\n");
    if !ok {
        exit(12);
    }
    mprotect(base, PAGE, PROT_READ | PROT_WRITE);
    if r32(base as *const u32) != 0x3333_0001 {
        print("protdemo: PROT_NONE data lost FAIL\n");
        exit(13);
    }

    // mprotect + CoW: ребёнок снимает запись (PROT_READ), затем возвращает
    // PROT_WRITE -> должна появиться приватная копия, родитель не меняется.
    w32(base as *mut u32, 0x4444_0001);
    let pid = fork();
    if pid < 0 {
        exit(14);
    }
    if pid == 0 {
        let a = mprotect(base, PAGE, PROT_READ);
        let v1 = r32(base as *const u32);
        let b = mprotect(base, PAGE, PROT_READ | PROT_WRITE);
        w32(base as *mut u32, 0x5555_0001);
        let v2 = r32(base as *const u32);
        print("protdemo: child3 mprotect=");
        print_i32(a);
        print("/");
        print_i32(b);
        print(" saw=");
        print_hex(v1);
        print(" now=");
        print_hex(v2);
        print("\n");
        if a == 0 && b == 0 && v1 == 0x4444_0001 && v2 == 0x5555_0001 {
            exit(7);
        }
        exit(70);
    }
    let st = wait_status(pid);
    let ok3 = wifexited(st) && wexitstatus(st) == 7;
    print("protdemo: child3 status=");
    print_hex(st as u32);
    print(" ok=");
    print_i32(if ok3 { 1 } else { 0 });
    print("\n");
    if !ok3 {
        exit(15);
    }
    let pv = r32(base as *const u32);
    print("protdemo: parent page0=");
    print_hex(pv);
    print("\n");
    if pv != 0x4444_0001 {
        print("protdemo: CoW isolation FAIL\n");
        exit(16);
    }
    // Родитель всё ещё может писать после возврата прав.
    w32(base as *mut u32, 0x6666_0001);
    if r32(base as *const u32) != 0x6666_0001 {
        print("protdemo: parent write FAIL\n");
        exit(17);
    }

    // Ребёнок на CoW-странице вызывает mprotect(PROT_READ) и пишет -> #PF
    // (COW-бит снят, запись запрещена), родитель не затронут.
    w32(base as *mut u32, 0x7777_0001);
    let pid = fork();
    if pid < 0 {
        exit(18);
    }
    if pid == 0 {
        let a = mprotect(base, PAGE, PROT_READ);
        print("protdemo: child4 mprotect(READ)=");
        print_i32(a);
        print("\n");
        w32(base as *mut u32, 0x8888_0001);
        print("protdemo: child4 UNEXPECTEDLY SURVIVED\n");
        exit(97);
    }
    let st = wait_status(pid);
    let ok = killed_by_pf(st);
    print("protdemo: child4 status=");
    print_hex(st as u32);
    print(" killed_by_pf=");
    print_i32(if ok { 1 } else { 0 });
    print("\n");
    if !ok {
        exit(19);
    }
    if r32(base as *const u32) != 0x7777_0001 {
        print("protdemo: parent after child4 FAIL\n");
        exit(20);
    }
    w32(base as *mut u32, 0x9999_0001);
    if r32(base as *const u32) != 0x9999_0001 {
        exit(21);
    }

    munmap(base, 3 * PAGE);
    print("protdemo: done\n");
    exit(0);
}
