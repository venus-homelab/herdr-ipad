// probe6: correct-signature FFI test.
// A: terminal_new with NULL allocator (official "default" convention)
// B: terminal_new with explicit malloc-vtable allocator
// C: render_state lifecycle with the same allocator
use std::os::raw::c_void;

type AllocFn = unsafe extern "C" fn(*mut c_void, usize, u8, usize) -> *mut c_void;
type FreeFn = unsafe extern "C" fn(*mut c_void, *mut c_void, usize, u8, usize);

#[repr(C)]
struct Vtable {
    alloc: Option<AllocFn>,
    resize: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, usize, u8, usize, usize) -> bool>,
    remap: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, usize, u8, usize, usize) -> *mut c_void>,
    free: Option<FreeFn>,
}
#[repr(C)]
struct Allocator { ctx: *mut c_void, vtable: *const Vtable }

unsafe extern "C" fn my_alloc(_ctx: *mut c_void, len: usize, align: u8, _ret: usize) -> *mut c_void {
    let mut p: *mut c_void = std::ptr::null_mut();
    extern "C" { fn posix_memalign(m: *mut *mut c_void, a: usize, s: usize) -> i32; }
    let align_usize: usize = 1usize << (align as usize).clamp(1, 12);
    let rc = posix_memalign(&mut p, align_usize, len);
    println!("   [alloc len={len} align={align} -> rc={rc}]");
    if rc == 0 { p } else { std::ptr::null_mut() }
}
unsafe extern "C" fn my_free(_ctx: *mut c_void, m: *mut c_void, _len: usize, _a: u8, _ret: usize) {
    extern "C" { fn free(p: *mut c_void); }
    free(m);
}
unsafe extern "C" fn my_resize(_c: *mut c_void, _m: *mut c_void, _ml: usize, _a: u8, _nl: usize, _r: usize) -> bool { false }
unsafe extern "C" fn my_remap(_c: *mut c_void, _m: *mut c_void, _ml: usize, _a: u8, _nl: usize, _r: usize) -> *mut c_void { std::ptr::null_mut() }

fn explicit_allocator() -> Allocator {
    let vt: &'static Vtable = Box::leak(Box::new(Vtable {
        alloc: Some(my_alloc),
        resize: Some(my_resize),
        remap: Some(my_remap),
        free: Some(my_free),
    }));
    Allocator { ctx: std::ptr::null_mut(), vtable: vt }
}

extern "C" {
    fn ghostty_terminal_new(alloc: *const Allocator, term: *mut *mut c_void, cols: u16, rows: u16) -> i32;
    fn ghostty_terminal_free(alloc: *const Allocator, term: *mut c_void);
    fn ghostty_render_state_new(alloc: *const Allocator, state: *mut *mut c_void) -> i32;
    fn ghostty_render_state_free(state: *mut c_void);
    fn ghostty_render_state_update(state: *mut c_void, term: *mut c_void) -> i32;
}

unsafe fn try_new(alloc: *const Allocator, cols: u16, rows: u16, tag: &str) -> *mut c_void {
    println!("{tag}: terminal_new(alloc={:p}, {cols}x{rows})", alloc);
    let mut term: *mut c_void = std::ptr::null_mut();
    let r = ghostty_terminal_new(alloc, &mut term, cols, rows);
    println!("{tag}:   -> rc={r} term={:p}", term);
    term
}

fn main() {
    unsafe {
        // A: NULL allocator（官方 default 约定）
        let null_alloc: *const Allocator = std::ptr::null();
        let t = try_new(null_alloc, 80, 24, "A(null-alloc)");
        if !t.is_null() {
            let null_alloc: *const Allocator = std::ptr::null();
            ghostty_terminal_free(null_alloc, t);
            println!("A: freed");
        }

        // B: 显式 malloc vtable
        let t2 = try_new(&explicit_allocator(), 80, 24, "B(explicit-alloc)");
        if !t2.is_null() {
            println!("B: render_state_new");
            let mut rs: *mut c_void = std::ptr::null_mut();
            let r = ghostty_render_state_new(&explicit_allocator(), &mut rs);
            println!("B:   -> rc={r} rs={:p}", rs);
            if r == 0 && !rs.is_null() {
                println!("B: render_state_update");
                let r2 = ghostty_render_state_update(rs, t2);
                println!("B:   -> {r2}");
                println!("B: render_state_free");
                ghostty_render_state_free(rs);
                println!("B:   freed");
            }
            ghostty_terminal_free(&explicit_allocator(), t2);
            println!("B: terminal freed");
        }
        println!("PROBE6_DONE");
    }
}
