// heapdemo: проверяет brk/mmap/munmap, stat, lseek, chdir/getcwd, time, getppid, unlink.
#![no_std]
#![no_main]

use kos_user::*;

fn print_cwd() {
    let mut cwd = [0u8; 128];
    let n = getcwd(&mut cwd);
    if n > 0 {
        write(1, &cwd[..n as usize]);
    } else {
        print("?");
    }
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("heapdemo: pid=");
    print_i32(getpid());
    print(" ppid=");
    print_i32(getppid());
    print("\n");

    let start = brk(0);
    print("heapdemo: brk start=");
    print_hex(start);
    print("\n");
    let want = start + 8192;
    let got = brk(want);
    print("heapdemo: brk(+8192)=");
    print_hex(got);
    if got != want {
        print(" FAIL\n");
        exit(1);
    }
    unsafe {
        let p = start as *mut u8;
        for i in 0..8192usize {
            core::ptr::write_volatile(p.add(i), (i as u8).wrapping_mul(3));
        }
        let mut ok = true;
        for i in 0..8192usize {
            if core::ptr::read_volatile(p.add(i)) != (i as u8).wrapping_mul(3) {
                ok = false;
            }
        }
        print("heapdemo: brk memory rw=");
        print(if ok { "ok\n" } else { "FAIL\n" });
        if !ok {
            exit(2);
        }
    }
    let shrunk = brk(start);
    print("heapdemo: brk shrink=");
    print_hex(shrunk);
    print("\n");

    let m = mmap(0, 8192, PROT_READ | PROT_WRITE, 0);
    print("heapdemo: mmap=");
    print_hex(m as u32);
    if m < 0 {
        print(" FAIL\n");
        exit(3);
    }
    unsafe {
        let p = m as *mut u32;
        for i in 0..2048usize {
            core::ptr::write_volatile(p.add(i), 0x1234_0000u32 + i as u32);
        }
        let v = core::ptr::read_volatile(p.add(1000));
        print("heapdemo: mmap rw=");
        print(if v == 0x1234_0000 + 1000 { "ok\n" } else { "FAIL\n" });
    }
    let ur = munmap(m as u32, 8192);
    print("heapdemo: munmap=");
    print_i32(ur);
    print("\n");

    let mut st: Stat = unsafe { core::mem::zeroed() };
    let r = stat("/hello.txt", &mut st);
    print("heapdemo: stat(/hello.txt)=");
    print_i32(r);
    print(" size=");
    print_i32(st.size as i32);
    print(" reg=");
    print_i32(if st.mode & S_IFMT == S_IFREG { 1 } else { 0 });
    print("\n");
    let r = stat("/bin", &mut st);
    print("heapdemo: stat(/bin) dir=");
    print_i32(if r == 0 && st.mode & S_IFMT == S_IFDIR { 1 } else { 0 });
    print("\n");

    let fd = open("/hello.txt");
    if fd < 0 {
        print("heapdemo: open failed\n");
        exit(4);
    }
    let end = lseek(fd, 0, 2);
    print("heapdemo: lseek end=");
    print_i32(end);
    let pos = lseek(fd, 6, 0);
    print(" pos=");
    print_i32(pos);
    let mut buf = [0u8; 64];
    let n = read(fd, &mut buf);
    print(" read=");
    print_i32(n);
    print(" text=");
    if n > 0 {
        write(1, &buf[..n as usize]);
    }
    close(fd);

    let mut t: u32 = 0;
    let now = time(&mut t);
    print("heapdemo: time=");
    print_i32(now);
    print(" t=");
    print_i32(t as i32);
    print("\n");

    print("heapdemo: cwd before=");
    print_cwd();
    print("\n");
    let c = chdir("/disk");
    print("heapdemo: chdir(/disk)=");
    print_i32(c);
    print(" cwd=");
    print_cwd();
    print("\n");
    let mut st2: Stat = unsafe { core::mem::zeroed() };
    let r = stat("readme.txt", &mut st2);
    print("heapdemo: stat(relative readme.txt)=");
    print_i32(r);
    print(" size=");
    print_i32(st2.size as i32);
    print("\n");
    chdir("/");
    print("heapdemo: cwd after=");
    print_cwd();
    print("\n");

    let fd = open_flags("/tmp/udemo.txt", O_CREAT | O_RDWR);
    print("heapdemo: open O_CREAT=");
    print_i32(fd);
    print("\n");
    if fd >= 0 {
        close(fd);
    }
    let u = unlink("/tmp/udemo.txt");
    print("heapdemo: unlink=");
    print_i32(u);
    let r = stat("/tmp/udemo.txt", &mut st);
    print(" stat after unlink=");
    print_i32(r);
    print("\n");
    print("heapdemo: done\n");
    exit(0);
}
