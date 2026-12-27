// Простой аллокатор кучи со связным списком свободных блоков.
// Куча — статический массив в .bss (не попадает в размер ELF-файла).

const HEAP_SIZE: usize = 2 * 1024 * 1024; // 2 МиБ
const HEADER: usize = 16; // размер заголовка блока
const MIN_SPLIT: usize = 16; // минимальный остаток для разделения

#[repr(align(16))]
struct Heap([u8; HEAP_SIZE]);

static mut HEAP: Heap = Heap([0; HEAP_SIZE]);

#[repr(C)]
struct Block {
    size: usize,
    next: *mut Block,
    free: usize,
    _pad: usize,
}

static mut HEAP_HEAD: *mut Block = core::ptr::null_mut();

pub fn init() {
    unsafe {
        let base = (&mut *core::ptr::addr_of_mut!(HEAP)).0.as_mut_ptr() as *mut Block;
        base.write(Block {
            size: HEAP_SIZE - HEADER,
            next: core::ptr::null_mut(),
            free: 1,
            _pad: 0,
        });
        HEAP_HEAD = base;
    }
}

fn align8(size: usize) -> usize {
    (size + 7) & !7
}

/// Выделяет `size` байт. Возвращает null, если памяти не хватило.
pub fn alloc(size: usize) -> *mut u8 {
    if size == 0 {
        return core::ptr::null_mut();
    }
    let size = align8(size);
    unsafe {
        let head = HEAP_HEAD;
        if head.is_null() {
            return core::ptr::null_mut();
        }
        let mut cur = head;
        while !cur.is_null() {
            let block = &mut *cur;
            if block.free != 0 && block.size >= size {
                if block.size >= size + HEADER + MIN_SPLIT {
                    let new_addr = (cur as *mut u8).add(HEADER + size) as *mut Block;
                    let new_block = &mut *new_addr;
                    new_block.size = block.size - size - HEADER;
                    new_block.next = block.next;
                    new_block.free = 1;
                    new_block._pad = 0;
                    block.size = size;
                    block.next = new_addr;
                }
                block.free = 0;
                return (cur as *mut u8).add(HEADER);
            }
            cur = block.next;
        }
        core::ptr::null_mut()
    }
}

/// Освобождает память, полученную из `alloc`, и склеивает соседние свободные блоки.
pub fn dealloc(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let block = ptr.sub(HEADER) as *mut Block;
        (*block).free = 1;

        let mut cur = HEAP_HEAD;
        while !cur.is_null() {
            let next = (*cur).next;
            if (*cur).free != 0 && !next.is_null() && (*next).free != 0 {
                let cur_end = (cur as *mut u8).add(HEADER + (*cur).size);
                if cur_end == next as *mut u8 {
                    (*cur).size += HEADER + (*next).size;
                    (*cur).next = (*next).next;
                    continue; // проверить следующий блок ещё раз
                }
            }
            cur = next;
        }
    }
}

/// Сколько байт занято полезной нагрузкой.
pub fn used_bytes() -> usize {
    unsafe {
        let mut total = 0;
        let mut cur = HEAP_HEAD;
        while !cur.is_null() {
            if (*cur).free == 0 {
                total += (*cur).size;
            }
            cur = (*cur).next;
        }
        total
    }
}

pub fn free_bytes() -> usize {
    unsafe {
        let mut total = 0;
        let mut cur = HEAP_HEAD;
        while !cur.is_null() {
            if (*cur).free != 0 {
                total += (*cur).size;
            }
            cur = (*cur).next;
        }
        total
    }
}

pub fn total_bytes() -> usize {
    HEAP_SIZE
}
