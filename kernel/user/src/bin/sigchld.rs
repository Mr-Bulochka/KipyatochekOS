// sigchld: SIGCHLD, sigaction, маски сигналов, вложенные обработчики (SA_NODEFER),
// SIGSTOP/SIGCONT и waitpid с WNOHANG/WUNTRACED и POSIX-статусом.
#![no_std]
#![no_main]

use kos_user::*;

static mut CHLD_COUNT: i32 = 0;
static mut USR1_COUNT: i32 = 0;
static mut NESTED: i32 = 0;
static mut NESTED_MAX: i32 = 0;

extern "C" fn on_chld(_sig: i32) {
    unsafe {
        CHLD_COUNT += 1;
    }
}

extern "C" fn on_usr1(_sig: i32) {
    unsafe {
        USR1_COUNT += 1;
    }
    print("sigchld: SIGUSR1 handler ran\n");
}

extern "C" fn on_usr2(_sig: i32) {
    unsafe {
        NESTED += 1;
        if NESTED > NESTED_MAX {
            NESTED_MAX = NESTED;
        }
        print("sigchld: SIGUSR2 depth=");
        print_i32(NESTED);
        print("\n");
        if NESTED == 1 {
            kill(getpid(), SIGUSR2);
        }
        NESTED -= 1;
    }
}

#[no_mangle]
pub extern "C" fn user_main() -> ! {
    print("sigchld: pid=");
    print_i32(getpid());
    print("\n");
    catch_flags(SIGCHLD, on_chld, 0, 0);
    catch_flags(SIGUSR1, on_usr1, 0, 0);
    catch_flags(SIGUSR2, on_usr2, 0, SA_NODEFER);

    // Маска: SIGUSR1 заблокирован, сигнал остаётся pending.
    let old = sigprocmask(SIG_BLOCK, 1 << SIGUSR1);
    print("sigchld: blocked mask=");
    print_hex(old as u32);
    kill(getpid(), SIGUSR1);
    print("sigchld: while blocked handler count=");
    print_i32(unsafe { USR1_COUNT });
    print("\n");
    sigprocmask(SIG_UNBLOCK, 1 << SIGUSR1);
    print("sigchld: after unblock handler count=");
    print_i32(unsafe { USR1_COUNT });
    print("\n");

    // Вложенный обработчик SIGUSR2 (SA_NODEFER).
    kill(getpid(), SIGUSR2);
    print("sigchld: nested max depth=");
    print_i32(unsafe { NESTED_MAX });
    print("\n");

    // WNOHANG + SIGCHLD.
    let pid = fork();
    if pid == 0 {
        sleep_ms(150);
        exit(7);
    }
    let mut status = 0i32;
    let r0 = waitpid(pid, &mut status, WNOHANG);
    print("sigchld: waitpid WNOHANG before exit=");
    print_i32(r0);
    print("\n");
    let mut tries = 0;
    while unsafe { CHLD_COUNT } == 0 && tries < 40 {
        sleep_ms(50);
        tries += 1;
    }
    print("sigchld: SIGCHLD handler count=");
    print_i32(unsafe { CHLD_COUNT });
    print("\n");
    let r1 = waitpid(pid, &mut status, 0);
    print("sigchld: waitpid=");
    print_i32(r1);
    print(" status=");
    print_hex(status as u32);
    print(" exited=");
    print_i32(if wifexited(status) { 1 } else { 0 });
    print(" code=");
    print_i32(wexitstatus(status));
    print("\n");

    // SIGSTOP/SIGCONT и WUNTRACED.
    let pid2 = fork();
    if pid2 == 0 {
        kill(getpid(), SIGSTOP);
        print("sigchld: child2 resumed by SIGCONT\n");
        exit(5);
    }
    let mut st2 = 0i32;
    let r2 = waitpid(pid2, &mut st2, WUNTRACED);
    print("sigchld: waitpid WUNTRACED=");
    print_i32(r2);
    print(" stopped=");
    print_i32(if wifstopped(st2) { 1 } else { 0 });
    print(" stopsig=");
    print_i32(wstopsig(st2));
    print(" status=");
    print_hex(st2 as u32);
    print("\n");
    kill(pid2, SIGCONT);
    let r3 = waitpid(pid2, &mut st2, 0);
    print("sigchld: after SIGCONT waitpid=");
    print_i32(r3);
    print(" exited=");
    print_i32(if wifexited(st2) { 1 } else { 0 });
    print(" code=");
    print_i32(wexitstatus(st2));
    print("\n");
    print("sigchld: done\n");
    exit(0);
}
