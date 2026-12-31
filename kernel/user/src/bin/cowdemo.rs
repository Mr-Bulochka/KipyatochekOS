// cowdemo: проверяет copy-on-write при fork: страницы mmap, brk и стека
// расшариваются, а запись в ребёнке и родителе создаёт приватные копии.
#![no_std]
#![no_main]

use kos_user::*;

const PAGES: u32 = 4;
const PAGE: u32 = 4096;

fn r32(p: *const u32) -> u32 {
    unsafe { core::ptr::read_volatile(p) }
}

fn w32(p: *mut u32, v: u32) {
    unsafe { core::ptr::write_volatile(p, v) }
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("cowdemo: pid=");
    print_i32(getpid());
    print(" starting CoW test\n");

    let m = mmap(0, PAGES * PAGE, PROT_READ | PROT_WRITE, 0);
    print("cowdemo: mmap=");
    print_hex(m as u32);
    print("\n");
    if m < 0 {
        print("cowdemo: mmap failed\n");
        exit(1);
    }
    let base = m as u32;
    // Заполняем 4 страницы шаблоном A (demand-zero материализуется записью).
    for p in 0..PAGES {
        let page = (base + p * PAGE) as *mut u32;
        for i in 0..(PAGE / 4) as usize {
            w32(page.wrapping_add(i), 0xA000_0000 + p * 0x1000 + i as u32);
        }
    }

    // Страница brk и локальная переменная на стеке — тоже CoW после fork.
    let heap = brk(0);
    let heap2 = brk(heap + PAGE);
    if heap2 != heap + PAGE {
        print("cowdemo: brk failed\n");
        exit(2);
    }
    w32(heap as *mut u32, 0x1111_AAAA);
    let mut marker: u32 = 0x1111_BBBB;

    let mut p1 = [0i32; 2]; // ребёнок -> родитель
    let mut p2 = [0i32; 2]; // родитель -> ребёнок
    if pipe(&mut p1) < 0 || pipe(&mut p2) < 0 {
        print("cowdemo: pipe failed\n");
        exit(3);
    }

    let pid = fork();
    if pid < 0 {
        print("cowdemo: fork failed\n");
        exit(4);
    }
    if pid == 0 {
        close(p1[0]);
        close(p2[1]);
        // Чтение расшаренных страниц не должно их копировать.
        let mut reads_ok = true;
        for p in 0..PAGES {
            let page = (base + p * PAGE) as *const u32;
            if r32(page.wrapping_add(100)) != 0xA000_0000 + p * 0x1000 + 100 {
                reads_ok = false;
            }
        }
        print("cowdemo: child sees parent data=");
        print(if reads_ok { "ok" } else { "FAIL" });
        print("\n");
        if !reads_ok {
            exit(10);
        }
        // Запись B во все 4 страницы -> 4 CoW-копии.
        for p in 0..PAGES {
            let page = (base + p * PAGE) as *mut u32;
            for i in 0..(PAGE / 4) as usize {
                w32(page.wrapping_add(i), 0xB000_0000 + p * 0x1000 + i as u32);
            }
        }
        w32(heap as *mut u32, 0x2222_CCCC);
        unsafe {
            core::ptr::write_volatile(&mut marker, 0x2222_DDDD);
        }
        let mut ok = true;
        for p in 0..PAGES {
            let page = (base + p * PAGE) as *const u32;
            if r32(page.wrapping_add(100)) != 0xB000_0000 + p * 0x1000 + 100 {
                ok = false;
            }
        }
        if r32(heap as *const u32) != 0x2222_CCCC || marker != 0x2222_DDDD {
            ok = false;
        }
        print("cowdemo: child own writes=");
        print(if ok { "ok" } else { "FAIL" });
        print("\n");
        let b = [1u8; 1];
        write(p1[1], &b);
        let mut r = [0u8; 1];
        read(p2[0], &mut r);
        if !ok {
            exit(11);
        }
        print("cowdemo: child done\n");
        exit(42);
    }

    close(p1[1]);
    close(p2[0]);
    // Ждём, пока ребёнок запишет свои копии, но ещё не выйдет.
    let mut b = [0u8; 1];
    read(p1[0], &mut b);
    // Пишем в страницу 0, пока ребёнок жив: refs > 1 -> создаётся копия.
    let page0 = base as *mut u32;
    w32(page0.wrapping_add(100), 0xC000_0000 + 100);
    print("cowdemo: parent wrote page0 while child alive\n");
    write(p2[1], &b);
    let mut status: i32 = 0;
    let waited = waitpid(pid, &mut status, 0);
    print("cowdemo: waitpid=");
    print_i32(waited);
    print(" status=");
    print_hex(status as u32);
    print(" code=");
    print_i32(if wifexited(status) {
        wexitstatus(status)
    } else {
        -1
    });
    print("\n");
    if waited != pid || !wifexited(status) || wexitstatus(status) != 42 {
        print("cowdemo: child status FAIL\n");
        exit(5);
    }
    // После выхода ребёнка refs == 1: запись в страницу 1 ломает CoW без копии.
    w32(
        ((base + PAGE) as *mut u32).wrapping_add(100),
        0xC000_1000 + 100,
    );
    let mut ok = true;
    if r32(page0.wrapping_add(100)) != 0xC000_0000 + 100 {
        ok = false;
    }
    if r32(((base + PAGE) as *const u32).wrapping_add(100)) != 0xC000_1000 + 100 {
        ok = false;
    }
    for p in 2..PAGES {
        let page = (base + p * PAGE) as *const u32;
        if r32(page.wrapping_add(100)) != 0xA000_0000 + p * 0x1000 + 100 {
            ok = false;
        }
    }
    if r32(heap as *const u32) != 0x1111_AAAA {
        ok = false;
    }
    if unsafe { core::ptr::read_volatile(&marker) } != 0x1111_BBBB {
        ok = false;
    }
    print("cowdemo: parent data intact=");
    print(if ok { "ok" } else { "FAIL" });
    print("\n");
    close(p1[0]);
    close(p2[1]);
    munmap(base, PAGES * PAGE);
    brk(heap);
    if !ok {
        exit(12);
    }
    print("cowdemo: done\n");
    exit(0);
}
