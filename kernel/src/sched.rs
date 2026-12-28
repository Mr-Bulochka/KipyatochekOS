// Кооперативный планировщик: задачи ядра (shell, idle, demo) и пользовательские
// процессы ring 3. Переключение контекста — вручную на ассемблере (context_switch),
// для пользовательских задач дополнительно меняются CR3 и TSS.esp0.

use crate::gdt;
use crate::interrupts;
use crate::memory;
use crate::oprintln;
use crate::user;
use core::arch::global_asm;

pub const MAX_TASKS: usize = 8;
pub const MAX_USER_TASKS: usize = MAX_TASKS - 3;
const STACK_SIZE: usize = 8192;
const USER_KSTACK_SIZE: usize = 16384;
const USER_SLICE_TICKS: u32 = 5;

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
"#
);

extern "C" {
    fn context_switch(old_esp: *mut u32, new_esp: u32);
    fn user_iret_stub();
}

#[derive(Clone, Copy, PartialEq)]
pub enum TaskKind {
    Kernel,
    User,
}

#[derive(Clone, Copy, PartialEq)]
enum TaskState {
    Ready,
    Running,
    Stopped,
}

impl TaskState {
    fn as_str(self) -> &'static str {
        match self {
            TaskState::Ready => "ready",
            TaskState::Running => "running",
            TaskState::Stopped => "stopped",
        }
    }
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
    exit_code: i32,
    slice: u32,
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
    exit_code: 0,
    slice: 0,
};

static mut TASKS: [Task; MAX_TASKS] = [EMPTY_TASK; MAX_TASKS];
static mut CURRENT: usize = 0;
static mut DEMO_COUNTER: u32 = 0;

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
            exit_code: 0,
            slice: 0,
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
            exit_code: 0,
            slice: 0,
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
            exit_code: 0,
            slice: 0,
        };
        CURRENT = 0;
        DEMO_COUNTER = 0;
    }
}

/// Создаёт пользовательскую задачу в свободном слоте (или переиспользует
/// остановленный слот). Возвращает pid.
pub fn spawn_user(
    name: &'static str,
    page_dir: u32,
    entry: u32,
    user_stack_top: u32,
) -> Result<usize, &'static str> {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let mut slot = None;
        for i in 3..MAX_TASKS {
            if !tasks[i].used {
                slot = Some(i);
                break;
            }
        }
        if slot.is_none() {
            // Переиспользуем самый старый остановленный пользовательский слот.
            for i in 3..MAX_TASKS {
                if tasks[i].used && tasks[i].kind == TaskKind::User && tasks[i].state == TaskState::Stopped {
                    slot = Some(i);
                    break;
                }
            }
        }
        let pid = slot.ok_or("too many user processes")?;
        let stack_idx = pid - 3;
        let kstacks = &mut *core::ptr::addr_of_mut!(USER_KSTACKS);
        let top = (kstacks[stack_idx].0.as_mut_ptr() as usize + USER_KSTACK_SIZE) & !15;
        let esp = prepare_user_stack(top as u32, entry, user_stack_top);
        tasks[pid] = Task {
            used: true,
            name,
            kind: TaskKind::User,
            esp,
            state: TaskState::Ready,
            switches: 0,
            page_dir,
            kernel_stack_top: top as u32,
            exit_code: 0,
            slice: USER_SLICE_TICKS,
        };
        Ok(pid)
    }
}

/// Отдаёт процессор следующей задаче (кооперативное переключение).
pub fn yield_now() {
    let flags = interrupts::disable_and_save();
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let cur = CURRENT;
        let mut next = cur;
        for step in 1..=MAX_TASKS {
            let cand = (cur + step) % MAX_TASKS;
            if tasks[cand].used && tasks[cand].state != TaskState::Stopped {
                next = cand;
                break;
            }
        }
        if next == cur {
            interrupts::restore(flags);
            return;
        }
        if tasks[cur].state != TaskState::Stopped {
            tasks[cur].state = TaskState::Ready;
        }
        tasks[next].state = TaskState::Running;
        tasks[next].switches = tasks[next].switches.wrapping_add(1);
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

pub fn current_pid() -> usize {
    unsafe { *core::ptr::addr_of!(CURRENT) }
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

pub fn mark_stopped(pid: usize, code: i32) {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if pid < MAX_TASKS {
            tasks[pid].state = TaskState::Stopped;
            tasks[pid].exit_code = code;
        }
    }
}

/// Ждёт завершения пользовательского процесса, отдавая процессор другим задачам.
pub fn wait_pid(pid: usize) -> i32 {
    if pid >= MAX_TASKS {
        return -1;
    }
    loop {
        let (state, code) = unsafe {
            let tasks = &*core::ptr::addr_of!(TASKS);
            (tasks[pid].state, tasks[pid].exit_code)
        };
        if state == TaskState::Stopped {
            return code;
        }
        yield_now();
    }
}

/// Проверка кванта времени для вытеснения пользовательской задачи по таймеру.
pub fn should_preempt() -> bool {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let cur = *core::ptr::addr_of!(CURRENT);
        if !tasks[cur].used
            || tasks[cur].kind != TaskKind::User
            || tasks[cur].state != TaskState::Running
        {
            return false;
        }
        if tasks[cur].slice > 0 {
            tasks[cur].slice -= 1;
        }
        if tasks[cur].slice == 0 {
            tasks[cur].slice = USER_SLICE_TICKS;
            return true;
        }
        false
    }
}

/// Останавливает задачу. Пользовательские процессы можно убивать, demo — тоже;
/// shell и idle защищены.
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
    if state == TaskState::Stopped {
        return Err("already stopped");
    }
    if kind == TaskKind::User {
        unsafe {
            let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
            tasks[pid].state = TaskState::Stopped;
            tasks[pid].exit_code = -9;
        }
        if pid == current_pid() {
            user::terminate_current(-9);
        }
        user::release_process(pid);
        return Ok(());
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
        oprintln!("PID  NAME     TYPE   STATE    SWITCHES EXIT");
        for (i, t) in tasks.iter().enumerate() {
            if !t.used {
                continue;
            }
            let kind = match t.kind {
                TaskKind::Kernel => "kernel",
                TaskKind::User => "user",
            };
            if t.kind == TaskKind::User {
                oprintln!(
                    "{:<4} {:<8} {:<6} {:<8} {:<8} {}",
                    i,
                    t.name,
                    kind,
                    t.state.as_str(),
                    t.switches,
                    t.exit_code
                );
            } else {
                oprintln!(
                    "{:<4} {:<8} {:<6} {:<8} {:<8} -",
                    i,
                    t.name,
                    kind,
                    t.state.as_str(),
                    t.switches
                );
            }
        }
        oprintln!("demo task counter: {}", *core::ptr::addr_of!(DEMO_COUNTER));
    }
}
