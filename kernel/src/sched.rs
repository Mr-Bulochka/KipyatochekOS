// Простой кооперативный планировщик: 3 задачи (shell, idle, demo).
// Переключение контекста — вручную на ассемблере (context_switch).

use crate::interrupts;
use crate::oprintln;
use core::arch::global_asm;

const TASK_COUNT: usize = 3;
const STACK_SIZE: usize = 8192;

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
"#
);

extern "C" {
    fn context_switch(old_esp: *mut u32, new_esp: u32);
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
    name: &'static str,
    esp: u32,
    state: TaskState,
    switches: u32,
}

const EMPTY_TASK: Task = Task {
    name: "",
    esp: 0,
    state: TaskState::Ready,
    switches: 0,
};

static mut TASKS: [Task; TASK_COUNT] = [EMPTY_TASK; TASK_COUNT];
static mut CURRENT: usize = 0;
static mut DEMO_COUNTER: u32 = 0;

#[repr(align(16))]
struct Stack([u8; STACK_SIZE]);

static mut STACKS: [Stack; 2] = [const { Stack([0; STACK_SIZE]) }; 2];

/// Готовит стек новой задачи так, чтобы `context_switch` после `ret` попал в `entry`.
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

pub fn init() {
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let stacks = &mut *core::ptr::addr_of_mut!(STACKS);
        tasks[0] = Task {
            name: "shell",
            esp: 0, // сохранится при первом yield
            state: TaskState::Running,
            switches: 0,
        };
        tasks[1] = Task {
            name: "idle",
            esp: prepare_stack(idle_task, &mut stacks[0]),
            state: TaskState::Ready,
            switches: 0,
        };
        tasks[2] = Task {
            name: "demo",
            esp: prepare_stack(demo_task, &mut stacks[1]),
            state: TaskState::Ready,
            switches: 0,
        };
        CURRENT = 0;
        DEMO_COUNTER = 0;
    }
}

/// Отдаёт процессор следующей задаче (кооперативное переключение).
pub fn yield_now() {
    let flags = interrupts::disable_and_save();
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        let cur = CURRENT;
        let mut next = cur;
        for step in 1..=TASK_COUNT {
            let cand = (cur + step) % TASK_COUNT;
            if tasks[cand].state != TaskState::Stopped {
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
        let old_esp = &mut tasks[cur].esp as *mut u32;
        let new_esp = tasks[next].esp;
        if new_esp != 0 {
            context_switch(old_esp, new_esp);
        }
    }
    interrupts::restore(flags);
}

/// Останавливает задачу (кроме shell и idle). Демо-задачу можно убить.
pub fn kill(pid: usize) -> Result<(), &'static str> {
    if pid >= TASK_COUNT {
        return Err("no such process");
    }
    if pid == 0 {
        return Err("cannot kill shell");
    }
    if pid == 1 {
        return Err("cannot kill idle");
    }
    unsafe {
        let tasks = &mut *core::ptr::addr_of_mut!(TASKS);
        if tasks[pid].state == TaskState::Stopped {
            return Err("already stopped");
        }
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
        oprintln!("PID  NAME   STATE    SWITCHES");
        for (i, t) in tasks.iter().enumerate() {
            oprintln!("{}    {:<6} {:<8} {}", i, t.name, t.state.as_str(), t.switches);
        }
        oprintln!("demo task counter: {}", *core::ptr::addr_of!(DEMO_COUNTER));
    }
}
