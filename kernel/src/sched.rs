// Планировщик задач: задачи ядра (shell, idle, demo) и пользовательские
// процессы ring 3. Состояния: ready/running/sleeping/blocked/stopped/zombie.
// Переключение контекста — вручную на ассемблере (context_switch), для
// пользовательских задач дополнительно меняются CR3 и TSS.esp0.

use crate::gdt;
use crate::interrupts;
use crate::memory;
use crate::oprintln;
use crate::pit;
use crate::user;
use core::arch::global_asm;

pub const MAX_TASKS: usize = 8;
pub const MAX_USER_TASKS: usize = MAX_TASKS - 3;
const STACK_SIZE: usize = 8192;
const USER_KSTACK_SIZE: usize = 16384;
const TASK_SLICE_TICKS: u32 = 5;

global_asm!(
    r#"
.att_syntax prefix
.section .text
.code32

// void context_switch(u32 *old_esp, u32 new_esp)
.global context_switch
context_switch:
    mov 4(%esp), %eax
    mov 8(%esp), %edx
    push %ebp
    push %ebx
    push %esi
    push %edi
    mov %esp, (%eax)
    mov %edx, %esp
    pop %edi
    pop %esi
    pop %ebx
    pop %ebp
    ret

// Первый вход в ring 3: на стеке уже лежит iret-кадр (eip, cs, eflags, esp, ss).
.global user_iret_stub
user_iret_stub:
    mov $0x23, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    xor %eax, %eax
    xor %ecx, %ecx
    xor %edx, %edx
    iret

// Возврат из системного вызова для процесса-ребёнка после fork:
// на стеке лежит копия TrapFrame (gs, fs, es, ds, pusha, vector, error, iret-кадр).
.global user_syscall_return_stub
user_syscall_return_stub:
    pop %gs
    pop %fs
    pop %es
    pop %ds
    popa
    add $8, %esp
    iret
"#
);

extern "C" {
    fn context_switch(old_esp: *mut u32, new_esp: u32);
    fn user_iret_stub();
    fn user_syscall_return_stub();
}

#[derive(Clone, Copy, PartialEq)]
pub enum TaskKind {
    Kernel,
    User,
}

#[derive(Clone, Copy, PartialEq)]
pub enum TaskState {
    Ready,
    Running,
    Sleeping,
    Blocked,
    Stopped,
    Zombie,
}

impl TaskState {
    fn as_str(self) -> &'static str {
        match self {
            TaskState::Ready => "ready",
            TaskState::Running => "running",
            TaskState::Sleeping => "sleeping",
            TaskState::Blocked => "blocked",
            TaskState::Stopped => "stopped",
            TaskState::Zombie => "zombie",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum BlockKind {
    None,
    Input,
    Child,
    Pipe,
}

#[derive(Clone, Copy)]
struct Task {
    used: bool,
    name: &'static str,
    kind: TaskKind,
    esp: u32,
    state: TaskState,
    switches: u32,
    page_dir: u32,
    kernel_stack_top: u32,
    exit_status: u32,
    stop_sig: u32,
    stop_reported: bool,
    slice: u32,
    wake_tick: u32,
    block_kind: BlockKind,
    parent: usize,
    reaped: bool,
    pgid: usize,
}

const EMPTY_TASK: Task = Task {
    used: false,
    name: "",
    kind: TaskKind::Kernel,
    esp: 0,
    state: TaskState::Ready,
    switches: 0,
    page_dir: 0,
    kernel_stack_top: 0,
    exit_status: 0,
    stop_sig: 0,
    stop_reported: false,
    slice: 0,
    wake_tick: 0,
    block_kind: BlockKind::None,
    parent: 0,
    reaped: true,
    pgid: 0,
};

static mut TASKS: [Task; MAX_TASKS] = [EMPTY_TASK; MAX_TASKS];
static mut CURRENT: usize = 0;
static mut DEMO_COUNTER: u32 = 0;
static mut FOREGROUND_PID: usize = 0;
static mut FOREGROUND_PGID: usize = 0;

#[repr(align(16))]
struct Stack([u8; STACK_SIZE]);

static mut STACKS: [Stack; 2] = [const { Stack([0; STACK_SIZE]) }; 2];

#[repr(align(16))]
struct UserKernelStack([u8; USER_KSTACK_SIZE]);

static mut USER_KSTACKS: [UserKernelStack; MAX_USER_TASKS] =
    [const { UserKernelStack([0; USER_KSTACK_SIZE]) }; MAX_USER_TASKS];

/// Готовит стек задачи ядра так, чтобы `context_switch` после `ret` попал в `entry`.
unsafe fn prepare_stack(entry: extern "C" fn() -> !, stack: &mut Stack) -> u32 {
    let top = (stack.0.as_mut_ptr() as usize + STACK_SIZE) & !15;
    let sp = top - 20;
    let p = sp as *mut u32;
    *p.add(0) = 0; // edi
    *p.add(1) = 0; // esi
    *p.add(2) = 0; // ebx
    *p.add(3) = 0; // ebp
    *p.add(4) = entry as usize as u32; // адрес возврата
    sp as u32
}

/// Готовит стек ядра пользовательской задачи для первого входа в ring 3.
unsafe fn prepare_user_stack(top: u32, entry: u32, user_stack_top: u32) -> u32 {
    let mut sp = top & !15;
    // iret-кадр: eip, cs, eflags, user esp, user ss.
    sp -= 20;
    let p = sp as *mut u32;
    *p.add(0) = entry;
    *p.add(1) = gdt::USER_CODE as u32;
    *p.add(2) = 0x202; // IF = 1
    *p.add(3) = user_stack_top;
    *p.add(4) = gdt::USER_DATA as u32;
    // Адрес возврата для context_switch -> user_iret_stub.
    sp -= 4;
    *(sp as *mut u32) = user_iret_stub as *const () as usize as u32;
    // Сохраняемые регистры, которые pop'ает context_switch: edi, esi, ebx, ebp.
    sp -= 16;
    let p = sp as *mut u32;
    *p.add(0) = 0;
    *p.add(1) = 0;
    *p.add(2) = 0;
    *p.add(3) = 0;
    sp
}

pub fn init() {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        for t in tasks.iter_mut() {
            *t = EMPTY_TASK;
        }
        let stacks = &mut *core::ptr::addr_of_mut!(STACKS);
        tasks[0] = Task {
            used: true,
            name: "shell",
            kind: TaskKind::Kernel,
            esp: 0, // сохранится при первом yield
            state: TaskState::Running,
            switches: 0,
            page_dir: 0,
            kernel_stack_top: 0,
            exit_status: 0,
            stop_sig: 0,
            stop_reported: false,
            slice: TASK_SLICE_TICKS,
            wake_tick: 0,
            block_kind: BlockKind::None,
            parent: 0,
            reaped: true,
            pgid: 0,
        };
        tasks[1] = Task {
            used: true,
            name: "idle",
            kind: TaskKind::Kernel,
            esp: prepare_stack(idle_task, &mut stacks[0]),
            state: TaskState::Ready,
            switches: 0,
            page_dir: 0,
            kernel_stack_top: 0,
            exit_status: 0,
            stop_sig: 0,
            stop_reported: false,
            slice: TASK_SLICE_TICKS,
            wake_tick: 0,
            block_kind: BlockKind::None,
            parent: 0,
            reaped: true,
            pgid: 0,
        };
        tasks[2] = Task {
            used: true,
            name: "demo",
            kind: TaskKind::Kernel,
            esp: prepare_stack(demo_task, &mut stacks[1]),
            state: TaskState::Ready,
            switches: 0,
            page_dir: 0,
            kernel_stack_top: 0,
            exit_status: 0,
            stop_sig: 0,
            stop_reported: false,
            slice: TASK_SLICE_TICKS,
            wake_tick: 0,
            block_kind: BlockKind::None,
            parent: 0,
            reaped: true,
            pgid: 0,
        };
        CURRENT = 0;
        DEMO_COUNTER = 0;
        FOREGROUND_PID = 0;
        FOREGROUND_PGID = 0;
    }
}

/// Ищет свободный слот пользовательского процесса: сначала неиспользуемый,
/// затем уже обработанный (reaped) зомби, затем любой зомби, затем остановленный.
fn alloc_user_slot() -> Option<usize> {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        for i in 3..MAX_TASKS {
            if !tasks[i].used {
                return Some(i);
            }
        }
        for i in 3..MAX_TASKS {
            if tasks[i].used
                && tasks[i].kind == TaskKind::User
                && tasks[i].state == TaskState::Zombie
                && tasks[i].reaped
            {
                return Some(i);
            }
        }
        for i in 3..MAX_TASKS {
            if tasks[i].used
                && tasks[i].kind == TaskKind::User
                && tasks[i].state == TaskState::Zombie
            {
                return Some(i);
            }
        }
        for i in 3..MAX_TASKS {
            if tasks[i].used
                && tasks[i].kind == TaskKind::User
                && tasks[i].state == TaskState::Stopped
                && tasks[i].reaped
            {
                return Some(i);
            }
        }
        None
    }
}

fn user_kernel_stack_top(pid: usize) -> u32 {
    let stack_idx = pid - 3;
    unsafe {
        let kstacks = &mut *core::ptr::addr_of_mut!(USER_KSTACKS);
        ((kstacks[stack_idx].0.as_mut_ptr() as usize + USER_KSTACK_SIZE) & !15) as u32
    }
}

/// Создаёт пользовательскую задачу в свободном слоте (или переиспользует
/// зомби). Возвращает pid. pgid == 0 означает собственную группу (pgid = pid).
pub fn spawn_user(
    name: &'static str,
    page_dir: u32,
    entry: u32,
    user_stack_top: u32,
    parent: usize,
    pgid: usize,
) -> Result<usize, &'static str> {
    unsafe {
        let pid = alloc_user_slot().ok_or("too many user processes")?;
        if (*core::ptr::addr_of!(TASKS))[pid].used {
            user::release_process(pid);
        }
        let top = user_kernel_stack_top(pid);
        let esp = prepare_user_stack(top, entry, user_stack_top);
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        tasks[pid] = Task {
            used: true,
            name,
            kind: TaskKind::User,
            esp,
            state: TaskState::Ready,
            switches: 0,
            page_dir,
            kernel_stack_top: top,
            exit_status: 0,
            stop_sig: 0,
            stop_reported: false,
            slice: TASK_SLICE_TICKS,
            wake_tick: 0,
            block_kind: BlockKind::None,
            parent,
            reaped: false,
            pgid: if pgid == 0 { pid } else { pgid },
        };
        Ok(pid)
    }
}

/// Создаёт процесс-ребёнка после fork: копирует iret-кадр родителя на стек
/// ядра ребёнка, но с eax = 0 (возврат fork в ребёнке).
pub fn spawn_forked(
    parent_pid: usize,
    page_dir: u32,
    frame: &interrupts::TrapFrame,
) -> Result<usize, &'static str> {
    unsafe {
        let pid = alloc_user_slot().ok_or("too many user processes")?;
        if (*core::ptr::addr_of!(TASKS))[pid].used {
            user::release_process(pid);
        }
        let top = user_kernel_stack_top(pid);
        // Кадр syscall_entry: 76 байт (gs..user_ss).
        let frame_size = core::mem::size_of::<interrupts::TrapFrame>() as u32;
        let frame_start = top - frame_size;
        let child_frame = &mut *(frame_start as *mut interrupts::TrapFrame);
        *child_frame = *frame;
        child_frame.eax = 0;
        // Адрес возврата для context_switch -> user_syscall_return_stub.
        let ret_slot = frame_start - 4;
        *(ret_slot as *mut u32) = user_syscall_return_stub as *const () as usize as u32;
        // Сохраняемые регистры для context_switch: edi, esi, ebx, ebp.
        let regs = ret_slot - 16;
        let p = regs as *mut u32;
        *p.add(0) = 0;
        *p.add(1) = 0;
        *p.add(2) = 0;
        *p.add(3) = 0;
        let name = task_name(parent_pid);
        let parent_pgid = task_pgid(parent_pid);
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        tasks[pid] = Task {
            used: true,
            name,
            kind: TaskKind::User,
            esp: regs,
            state: TaskState::Ready,
            switches: 0,
            page_dir,
            kernel_stack_top: top,
            exit_status: 0,
            stop_sig: 0,
            stop_reported: false,
            slice: TASK_SLICE_TICKS,
            wake_tick: 0,
            block_kind: BlockKind::None,
            parent: parent_pid,
            reaped: false,
            pgid: if parent_pgid == 0 { parent_pid } else { parent_pgid },
        };
        Ok(pid)
    }
}

fn is_runnable(state: TaskState) -> bool {
    matches!(state, TaskState::Ready | TaskState::Running)
}

/// Отдаёт процессор следующей готовой задаче (кооперативное переключение).
/// Задачи в состояниях sleeping/blocked/stopped/zombie не выбираются.
pub fn yield_now() {
    let flags = interrupts::disable_and_save();
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let cur = CURRENT;
        let mut next = cur;
        for step in 1..=MAX_TASKS {
            let cand = (cur + step) % MAX_TASKS;
            if tasks[cand].used && is_runnable(tasks[cand].state) {
                next = cand;
                break;
            }
        }
        if next == cur {
            if tasks[cur].used && is_runnable(tasks[cur].state) {
                tasks[cur].state = TaskState::Running;
                tasks[cur].slice = TASK_SLICE_TICKS;
            }
            interrupts::restore(flags);
            return;
        }
        if tasks[cur].state == TaskState::Running {
            tasks[cur].state = TaskState::Ready;
        }
        tasks[next].state = TaskState::Running;
        tasks[next].switches = tasks[next].switches.wrapping_add(1);
        tasks[next].slice = TASK_SLICE_TICKS;
        CURRENT = next;
        // Переключаем адресное пространство и стек ядра для TSS.
        if tasks[next].kind == TaskKind::User {
            memory::switch_page_dir(tasks[next].page_dir);
            gdt::set_kernel_stack(tasks[next].kernel_stack_top);
        } else {
            memory::switch_page_dir(memory::kernel_page_dir());
        }
        let old_esp = &mut tasks[cur].esp as *mut u32;
        let new_esp = tasks[next].esp;
        if new_esp != 0 {
            context_switch(old_esp, new_esp);
        }
    }
    interrupts::restore(flags);
}

/// Переводит текущую задачу в сон на указанное число тиков PIT.
pub fn sleep_ticks(ticks: u32) {
    if ticks == 0 {
        yield_now();
        return;
    }
    let flags = interrupts::disable_and_save();
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let cur = CURRENT;
        tasks[cur].state = TaskState::Sleeping;
        tasks[cur].wake_tick = pit::ticks().wrapping_add(ticks);
        tasks[cur].block_kind = BlockKind::None;
    }
    yield_now();
    interrupts::restore(flags);
}

/// Блокирует текущую задачу до события указанного типа.
pub fn block_current(kind: BlockKind) {
    let flags = interrupts::disable_and_save();
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let cur = CURRENT;
        if tasks[cur].state == TaskState::Running || tasks[cur].state == TaskState::Ready {
            tasks[cur].state = TaskState::Blocked;
            tasks[cur].block_kind = kind;
        }
    }
    yield_now();
    interrupts::restore(flags);
}

/// Будит задачу (из blocked/sleeping в ready).
pub fn wake(pid: usize) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS
            && tasks[pid].used
            && matches!(tasks[pid].state, TaskState::Blocked | TaskState::Sleeping)
        {
            tasks[pid].state = TaskState::Ready;
            tasks[pid].block_kind = BlockKind::None;
        }
    }
}

/// Будит все задачи, ожидающие событие указанного типа.
pub fn wake_kind(kind: BlockKind) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        for t in tasks.iter_mut() {
            if t.used && t.state == TaskState::Blocked && t.block_kind == kind {
                t.state = TaskState::Ready;
                t.block_kind = BlockKind::None;
            }
        }
    }
}

/// Вызывается из IRQ0: будит спящие задачи, уменьшает квант текущей задачи
/// (в том числе задач ядра) и возвращает true, если пора вытеснить.
pub fn on_tick() -> bool {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let now = pit::ticks();
        for t in tasks.iter_mut() {
            if t.used
                && t.state == TaskState::Sleeping
                && (now as i32).wrapping_sub(t.wake_tick as i32) >= 0
            {
                t.state = TaskState::Ready;
                t.wake_tick = 0;
            }
        }
        let cur = CURRENT;
        if !tasks[cur].used || tasks[cur].state != TaskState::Running {
            return false;
        }
        if tasks[cur].slice > 0 {
            tasks[cur].slice -= 1;
        }
        if tasks[cur].slice == 0 {
            tasks[cur].slice = TASK_SLICE_TICKS;
            return true;
        }
        false
    }
}

pub fn current_pid() -> usize {
    unsafe { *core::ptr::addr_of!(CURRENT) }
}

/// Остановлена ли текущая задача (нужно, чтобы отложить yield до EOI/возврата).
pub fn current_task_stopped() -> bool {
    unsafe {
        let cur = *core::ptr::addr_of!(CURRENT);
        cur < MAX_TASKS
            && (*core::ptr::addr_of!(TASKS))[cur].used
            && (*core::ptr::addr_of!(TASKS))[cur].state == TaskState::Stopped
    }
}

pub fn set_foreground(pid: usize) {
    unsafe {
        *core::ptr::addr_of_mut!(FOREGROUND_PID) = pid;
        *core::ptr::addr_of_mut!(FOREGROUND_PGID) = if pid < MAX_TASKS {
            (*core::ptr::addr_of!(TASKS))[pid].pgid
        } else {
            0
        };
    }
}

pub fn set_foreground_pgid(pgid: usize) {
    unsafe {
        *core::ptr::addr_of_mut!(FOREGROUND_PGID) = pgid;
        *core::ptr::addr_of_mut!(FOREGROUND_PID) = 0;
    }
}

pub fn foreground_pid() -> usize {
    unsafe { *core::ptr::addr_of!(FOREGROUND_PID) }
}

pub fn foreground_pgid() -> usize {
    unsafe { *core::ptr::addr_of!(FOREGROUND_PGID) }
}

pub fn task_is_user(pid: usize) -> bool {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        pid < MAX_TASKS && tasks[pid].used && tasks[pid].kind == TaskKind::User
    }
}

/// Процесс завершился (зомби) и ждёт wait.
pub fn task_is_zombie(pid: usize) -> bool {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        pid < MAX_TASKS && tasks[pid].used && tasks[pid].state == TaskState::Zombie
    }
}

/// Процесс остановлен сигналом (SIGSTOP/SIGTSTP), но жив.
pub fn task_is_job_stopped(pid: usize) -> bool {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        pid < MAX_TASKS && tasks[pid].used && tasks[pid].state == TaskState::Stopped
    }
}

pub fn task_is_alive(pid: usize) -> bool {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        pid < MAX_TASKS
            && tasks[pid].used
            && tasks[pid].kind == TaskKind::User
            && !matches!(tasks[pid].state, TaskState::Zombie)
    }
}

pub fn task_state_str(pid: usize) -> &'static str {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS && tasks[pid].used {
            tasks[pid].state.as_str()
        } else {
            "?"
        }
    }
}

pub fn task_exit_status(pid: usize) -> u32 {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].exit_status
        } else {
            0
        }
    }
}

/// Код возврата в стиле shell: exit code или 128+signal.
pub fn status_to_code(status: u32) -> i32 {
    if status & 0x7f == 0 {
        ((status >> 8) & 0xff) as i32
    } else if status & 0x7f != 0x7f {
        128 + (status & 0x7f) as i32
    } else {
        128 + ((status >> 8) & 0xff) as i32
    }
}

pub fn encode_exit(code: i32) -> u32 {
    ((code as u32) & 0xff) << 8
}

pub fn encode_signal(sig: u32) -> u32 {
    sig & 0x7f
}

pub fn encode_stop(sig: u32) -> u32 {
    0x7f | ((sig & 0xff) << 8)
}

pub fn task_exit_code(pid: usize) -> i32 {
    status_to_code(task_exit_status(pid))
}

pub fn task_parent(pid: usize) -> usize {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].parent
        } else {
            0
        }
    }
}

pub fn task_pgid(pid: usize) -> usize {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].pgid
        } else {
            0
        }
    }
}

pub fn set_pgid(pid: usize, pgid: usize) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].pgid = pgid;
        }
    }
}

pub fn task_reaped(pid: usize) -> bool {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        pid < MAX_TASKS && tasks[pid].reaped
    }
}

pub fn mark_reaped(pid: usize) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].reaped = true;
        }
    }
}

pub fn set_page_dir(pid: usize, page_dir: u32) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].page_dir = page_dir;
        }
    }
}

pub fn set_task_name(pid: usize, name: &'static str) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].name = name;
        }
    }
}

/// Дети завершившегося процесса: зомби помечаются обработанными,
/// а живые (включая остановленные) переходят к shell (pid 0).
pub fn reparent_children(pid: usize) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        for i in 3..MAX_TASKS {
            if tasks[i].used && tasks[i].kind == TaskKind::User && tasks[i].parent == pid {
                if tasks[i].state == TaskState::Zombie {
                    tasks[i].reaped = true;
                } else {
                    tasks[i].parent = 0;
                }
            }
        }
    }
}

pub fn task_name(pid: usize) -> &'static str {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS && tasks[pid].used {
            tasks[pid].name
        } else {
            "?"
        }
    }
}

pub fn task_page_dir(pid: usize) -> u32 {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].page_dir
        } else {
            0
        }
    }
}

pub fn clear_page_dir(pid: usize) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].page_dir = 0;
        }
    }
}

/// Процесс завершился: состояние zombie, статус POSIX.
pub fn mark_zombie(pid: usize, status: u32) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].state = TaskState::Zombie;
            tasks[pid].exit_status = status;
            tasks[pid].stop_sig = 0;
            tasks[pid].stop_reported = false;
            tasks[pid].reaped = false;
            tasks[pid].block_kind = BlockKind::None;
        }
    }
}

/// Останавливает процесс сигналом (job control), сохраняя его контекст.
pub fn mark_job_stopped(pid: usize, sig: u32) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].state = TaskState::Stopped;
            tasks[pid].stop_sig = sig;
            tasks[pid].stop_reported = false;
            tasks[pid].block_kind = BlockKind::None;
        }
    }
}

/// Продолжает остановленный процесс (SIGCONT).
pub fn resume_job(pid: usize) -> bool {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS
            && tasks[pid].used
            && tasks[pid].kind == TaskKind::User
            && tasks[pid].state == TaskState::Stopped
        {
            tasks[pid].state = TaskState::Ready;
            tasks[pid].stop_sig = 0;
            return true;
        }
        false
    }
}

pub fn task_stop_sig(pid: usize) -> u32 {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].stop_sig
        } else {
            0
        }
    }
}

pub fn take_stop_report(pid: usize) -> bool {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS && tasks[pid].state == TaskState::Stopped && !tasks[pid].stop_reported {
            tasks[pid].stop_reported = true;
            true
        } else {
            false
        }
    }
}

/// Ждёт завершения пользовательского процесса (shell), блокируя задачу shell.
/// Возвращает код возврата (exit code или 128+signal); остановленный процесс
/// не забирается, а возвращается 128+SIGSTOP-подобный код.
pub fn wait_pid(pid: usize) -> i32 {
    if pid >= MAX_TASKS {
        return -1;
    }
    loop {
        if task_is_zombie(pid) {
            let code = task_exit_code(pid);
            mark_reaped(pid);
            return code;
        }
        if task_is_job_stopped(pid) {
            return 128 + task_stop_sig(pid) as i32;
        }
        if !task_is_user(pid) {
            return -1;
        }
        block_current(BlockKind::Child);
    }
}

/// Проверка кванта времени (оставлена для совместимости; используется on_tick).
pub fn should_preempt() -> bool {
    on_tick()
}

/// Останавливает задачу ядра (demo). Пользовательские процессы убиваются
/// через user::send_signal(SIGKILL).
pub fn kill(pid: usize) -> Result<(), &'static str> {
    if pid >= MAX_TASKS {
        return Err("no such process");
    }
    if pid == 0 {
        return Err("cannot kill shell");
    }
    if pid == 1 {
        return Err("cannot kill idle");
    }
    let (used, state, kind) = unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        (tasks[pid].used, tasks[pid].state, tasks[pid].kind)
    };
    if !used {
        return Err("no such process");
    }
    if state == TaskState::Stopped || state == TaskState::Zombie {
        return Err("already stopped");
    }
    if kind == TaskKind::User {
        return Err("use signals for user processes");
    }
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        tasks[pid].state = TaskState::Stopped;
    }
    Ok(())
}

extern "C" fn idle_task() -> ! {
    // Новая задача стартует с запрещёнными прерываниями (yield_now делал cli).
    interrupts::enable();
    loop {
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack, preserves_flags));
        }
        yield_now();
    }
}

extern "C" fn demo_task() -> ! {
    interrupts::enable();
    loop {
        unsafe {
            DEMO_COUNTER = DEMO_COUNTER.wrapping_add(1);
        }
        yield_now();
    }
}

pub fn print_tasks() {
    unsafe {
        let tasks = &*core::ptr::addr_of!(TASKS);
        oprintln!("PID  NAME     TYPE   STATE    SWITCHES PGID EXIT");
        for (i, t) in tasks.iter().enumerate() {
            if !t.used {
                continue;
            }
            let kind = match t.kind {
                TaskKind::Kernel => "kernel",
                TaskKind::User => "user",
            };
            if t.kind == TaskKind::User {
                if t.state == TaskState::Zombie || t.state == TaskState::Stopped {
                    oprintln!(
                        "{:<4} {:<8} {:<6} {:<8} {:<8} {:<4} {}",
                        i,
                        t.name,
                        kind,
                        t.state.as_str(),
                        t.switches,
                        t.pgid,
                        status_to_code(t.exit_status)
                    );
                } else {
                    oprintln!(
                        "{:<4} {:<8} {:<6} {:<8} {:<8} {:<4} -",
                        i,
                        t.name,
                        kind,
                        t.state.as_str(),
                        t.switches,
                        t.pgid
                    );
                }
            } else {
                oprintln!(
                    "{:<4} {:<8} {:<6} {:<8} {:<8} {:<4} -",
                    i,
                    t.name,
                    kind,
                    t.state.as_str(),
                    t.switches,
                    t.pgid
                );
            }
        }
        oprintln!("demo task counter: {}", *core::ptr::addr_of!(DEMO_COUNTER));
    }
}
