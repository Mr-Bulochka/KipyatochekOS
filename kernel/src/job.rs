// Таблица заданий shell (job control): фоновые и остановленные процессы,
// группы процессов (pgid), состояния Running/Stopped/Done.

use crate::sched;

pub const MAX_JOBS: usize = 8;
const NAME_MAX: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub enum JobState {
    Running,
    Stopped,
    Done,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Running => "Running",
            JobState::Stopped => "Stopped",
            JobState::Done => "Done",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Job {
    pub used: bool,
    pub id: usize,
    pub pgid: usize,
    pub leader: usize,
    pub name: [u8; NAME_MAX],
    pub name_len: usize,
    pub state: JobState,
    pub status: u32,
    pub stop_sig: u32,
}

const EMPTY_JOB: Job = Job {
    used: false,
    id: 0,
    pgid: 0,
    leader: 0,
    name: [0; NAME_MAX],
    name_len: 0,
    state: JobState::Done,
    status: 0,
    stop_sig: 0,
};

static mut JOBS: [Job; MAX_JOBS] = [EMPTY_JOB; MAX_JOBS];

impl Job {
    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }
}

pub fn init() {
    unsafe {
        let jobs = &mut *core::ptr::addr_of_mut!(JOBS);
        for j in jobs.iter_mut() {
            *j = EMPTY_JOB;
        }
    }
}

pub fn add(leader: usize, pgid: usize, name: &str) -> usize {
    unsafe {
        let jobs = &mut *core::ptr::addr_of_mut!(JOBS);
        let slot = match jobs.iter().position(|j| !j.used) {
            Some(s) => s,
            None => return 0,
        };
        let mut id = 1usize;
        while jobs.iter().any(|j| j.used && j.id == id) {
            id += 1;
        }
        let mut j = EMPTY_JOB;
        j.used = true;
        j.id = id;
        j.pgid = if pgid == 0 { leader } else { pgid };
        j.leader = leader;
        let n = name.len().min(NAME_MAX);
        j.name[..n].copy_from_slice(&name.as_bytes()[..n]);
        j.name_len = n;
        j.state = JobState::Running;
        jobs[slot] = j;
        id
    }
}

pub fn get(id: usize) -> Option<&'static Job> {
    unsafe {
        let jobs = &*core::ptr::addr_of!(JOBS);
        jobs.iter().find(|j| j.used && j.id == id)
    }
}

pub fn get_mut(id: usize) -> Option<&'static mut Job> {
    unsafe {
        let jobs = &mut *core::ptr::addr_of_mut!(JOBS);
        jobs.iter_mut().find(|j| j.used && j.id == id)
    }
}

/// Номер задания по умолчанию: последнее активное (или последнее вообще).
pub fn default_job() -> Option<usize> {
    unsafe {
        let jobs = &*core::ptr::addr_of!(JOBS);
        let mut best: Option<&Job> = None;
        for j in jobs.iter() {
            if j.used && j.state != JobState::Done {
                if best.map(|b| j.id > b.id).unwrap_or(true) {
                    best = Some(j);
                }
            }
        }
        if best.is_none() {
            for j in jobs.iter() {
                if j.used {
                    if best.map(|b| j.id > b.id).unwrap_or(true) {
                        best = Some(j);
                    }
                }
            }
        }
        best.map(|j| j.id)
    }
}

pub fn remove(id: usize) {
    unsafe {
        let jobs = &mut *core::ptr::addr_of_mut!(JOBS);
        for j in jobs.iter_mut() {
            if j.used && j.id == id {
                *j = EMPTY_JOB;
            }
        }
    }
}

/// Обновляет состояния заданий по таблице задач. Зомби-лидеры помечаются
/// обработанными (их статус сохраняется в задании), чтобы слоты освобождались.
pub fn update() {
    unsafe {
        let jobs = &mut *core::ptr::addr_of_mut!(JOBS);
        for j in jobs.iter_mut() {
            if !j.used {
                continue;
            }
            let leader = j.leader;
            if !sched::task_is_user(leader) {
                if j.state != JobState::Done {
                    j.state = JobState::Done;
                }
                continue;
            }
            if sched::task_is_zombie(leader) {
                if j.state != JobState::Done {
                    j.status = sched::task_exit_status(leader);
                    j.state = JobState::Done;
                    sched::mark_reaped(leader);
                }
            } else if sched::task_is_job_stopped(leader) {
                j.state = JobState::Stopped;
                j.stop_sig = sched::task_stop_sig(leader);
            } else {
                j.state = JobState::Running;
            }
        }
    }
}

pub fn print_jobs() {
    update();
    unsafe {
        let jobs = &*core::ptr::addr_of!(JOBS);
        let mut any = false;
        for j in jobs.iter() {
            if !j.used {
                continue;
            }
            any = true;
            match j.state {
                JobState::Running => {
                    crate::oprintln!("[{}] {} Running  {}", j.id, j.leader, j.name_str());
                }
                JobState::Stopped => {
                    if j.stop_sig != 0 {
                        crate::oprintln!(
                            "[{}] {} Stopped (signal {})  {}",
                            j.id,
                            j.leader,
                            j.stop_sig,
                            j.name_str()
                        );
                    } else {
                        crate::oprintln!("[{}] {} Stopped  {}", j.id, j.leader, j.name_str());
                    }
                }
                JobState::Done => {
                    if j.status & 0x7f != 0 && j.status & 0x7f != 0x7f {
                        crate::oprintln!(
                            "[{}] {} Done (killed by signal {})  {}",
                            j.id,
                            j.leader,
                            j.status & 0x7f,
                            j.name_str()
                        );
                    } else {
                        crate::oprintln!(
                            "[{}] {} Done (exit {})  {}",
                            j.id,
                            j.leader,
                            sched::status_to_code(j.status),
                            j.name_str()
                        );
                    }
                }
            }
        }
        if !any {
            crate::oprintln!("no jobs");
        }
    }
}
