// Состояние shell: переменные окружения, алиасы и код возврата последней команды.

const MAX_VARS: usize = 24;
const VAR_NAME: usize = 24;
const VAR_VAL: usize = 96;

#[derive(Clone, Copy)]
struct Var {
    used: bool,
    name: [u8; VAR_NAME],
    name_len: usize,
    val: [u8; VAR_VAL],
    val_len: usize,
}

const EMPTY_VAR: Var = Var {
    used: false,
    name: [0; VAR_NAME],
    name_len: 0,
    val: [0; VAR_VAL],
    val_len: 0,
};

static mut VARS: [Var; MAX_VARS] = [EMPTY_VAR; MAX_VARS];

const MAX_ALIASES: usize = 24;
const ALIAS_NAME: usize = 24;
const ALIAS_VAL: usize = 128;

#[derive(Clone, Copy)]
struct Alias {
    used: bool,
    name: [u8; ALIAS_NAME],
    name_len: usize,
    val: [u8; ALIAS_VAL],
    val_len: usize,
}

const EMPTY_ALIAS: Alias = Alias {
    used: false,
    name: [0; ALIAS_NAME],
    name_len: 0,
    val: [0; ALIAS_VAL],
    val_len: 0,
};

static mut ALIASES: [Alias; MAX_ALIASES] = [EMPTY_ALIAS; MAX_ALIASES];
static mut LAST_STATUS: i32 = 0;

fn copy_str(dst: &mut [u8], s: &str) -> usize {
    let n = s.len().min(dst.len());
    dst[..n].copy_from_slice(&s.as_bytes()[..n]);
    n
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < VAR_NAME
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn init() {
    let defaults: [(&str, &str); 8] = [
        ("USER", "root"),
        ("HOME", "/"),
        ("HOSTNAME", "kos"),
        ("PATH", "/bin:/"),
        ("SHELL", "/bin/kos-sh"),
        ("PWD", "/"),
        ("OLDPWD", "/"),
        ("VERSION", "0.5"),
    ];
    for (k, v) in defaults {
        let _ = set(k, v);
    }
}

pub fn get(name: &str) -> Option<&'static str> {
    unsafe {
        let vars = &*core::ptr::addr_of!(VARS);
        for v in vars.iter() {
            if v.used {
                let n = core::str::from_utf8_unchecked(&v.name[..v.name_len]);
                if n == name {
                    return Some(core::str::from_utf8_unchecked(&v.val[..v.val_len]));
                }
            }
        }
        None
    }
}

pub fn set(name: &str, value: &str) -> Result<(), &'static str> {
    if !valid_name(name) {
        return Err("bad variable name");
    }
    unsafe {
        let vars = &mut *core::ptr::addr_of_mut!(VARS);
        let mut free = None;
        for (i, v) in vars.iter_mut().enumerate() {
            if v.used {
                let n = core::str::from_utf8_unchecked(&v.name[..v.name_len]);
                if n == name {
                    v.val_len = copy_str(&mut v.val, value);
                    return Ok(());
                }
            } else if free.is_none() {
                free = Some(i);
            }
        }
        match free {
            Some(i) => {
                let v = &mut vars[i];
                v.used = true;
                v.name_len = copy_str(&mut v.name, name);
                v.val_len = copy_str(&mut v.val, value);
                Ok(())
            }
            None => Err("too many variables"),
        }
    }
}

pub fn unset(name: &str) -> bool {
    unsafe {
        let vars = &mut *core::ptr::addr_of_mut!(VARS);
        for v in vars.iter_mut() {
            if v.used {
                let n = core::str::from_utf8_unchecked(&v.name[..v.name_len]);
                if n == name {
                    *v = EMPTY_VAR;
                    return true;
                }
            }
        }
        false
    }
}

/// Количество установленных переменных окружения.
pub fn var_count() -> usize {
    unsafe {
        let vars = &*core::ptr::addr_of!(VARS);
        vars.iter().filter(|v| v.used).count()
    }
}

/// Переменная окружения по индексу (для передачи envp пользовательским программам).
pub fn var_at(index: usize) -> Option<(&'static str, &'static str)> {
    unsafe {
        let vars = &*core::ptr::addr_of!(VARS);
        let mut n = 0usize;
        for v in vars.iter() {
            if v.used {
                if n == index {
                    let name = core::str::from_utf8_unchecked(&v.name[..v.name_len]);
                    let val = core::str::from_utf8_unchecked(&v.val[..v.val_len]);
                    return Some((name, val));
                }
                n += 1;
            }
        }
        None
    }
}

pub fn print_vars() {
    unsafe {
        let vars = &*core::ptr::addr_of!(VARS);
        for v in vars.iter() {
            if v.used {
                let n = core::str::from_utf8_unchecked(&v.name[..v.name_len]);
                let val = core::str::from_utf8_unchecked(&v.val[..v.val_len]);
                crate::oprintln!("{}={}", n, val);
            }
        }
    }
}

pub fn alias_get(name: &str) -> Option<&'static str> {
    unsafe {
        let aliases = &*core::ptr::addr_of!(ALIASES);
        for a in aliases.iter() {
            if a.used {
                let n = core::str::from_utf8_unchecked(&a.name[..a.name_len]);
                if n == name {
                    return Some(core::str::from_utf8_unchecked(&a.val[..a.val_len]));
                }
            }
        }
        None
    }
}

pub fn alias_set(name: &str, value: &str) -> Result<(), &'static str> {
    if !valid_name(name) {
        return Err("bad alias name");
    }
    unsafe {
        let aliases = &mut *core::ptr::addr_of_mut!(ALIASES);
        let mut free = None;
        for (i, a) in aliases.iter_mut().enumerate() {
            if a.used {
                let n = core::str::from_utf8_unchecked(&a.name[..a.name_len]);
                if n == name {
                    a.val_len = copy_str(&mut a.val, value);
                    return Ok(());
                }
            } else if free.is_none() {
                free = Some(i);
            }
        }
        match free {
            Some(i) => {
                let a = &mut aliases[i];
                a.used = true;
                a.name_len = copy_str(&mut a.name, name);
                a.val_len = copy_str(&mut a.val, value);
                Ok(())
            }
            None => Err("too many aliases"),
        }
    }
}

pub fn alias_remove(name: &str) -> bool {
    unsafe {
        let aliases = &mut *core::ptr::addr_of_mut!(ALIASES);
        for a in aliases.iter_mut() {
            if a.used {
                let n = core::str::from_utf8_unchecked(&a.name[..a.name_len]);
                if n == name {
                    *a = EMPTY_ALIAS;
                    return true;
                }
            }
        }
        false
    }
}

pub fn alias_clear() {
    unsafe {
        let aliases = &mut *core::ptr::addr_of_mut!(ALIASES);
        for a in aliases.iter_mut() {
            *a = EMPTY_ALIAS;
        }
    }
}

pub fn print_aliases() {
    unsafe {
        let aliases = &*core::ptr::addr_of!(ALIASES);
        let mut any = false;
        for a in aliases.iter() {
            if a.used {
                let n = core::str::from_utf8_unchecked(&a.name[..a.name_len]);
                let val = core::str::from_utf8_unchecked(&a.val[..a.val_len]);
                crate::oprintln!("{}='{}'", n, val);
                any = true;
            }
        }
        if !any {
            crate::oprintln!("(no aliases)");
        }
    }
}

pub fn last_status() -> i32 {
    unsafe { *core::ptr::addr_of!(LAST_STATUS) }
}

pub fn set_status(status: i32) {
    unsafe {
        LAST_STATUS = status;
    }
}
