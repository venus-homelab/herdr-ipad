// probe4: replicate the exact FFI sequence the server runs on client attach:
// terminal_new -> render_state_new -> render_state_update -> free x2
use std::os::raw::c_void;

extern "C" {
    fn ghostty_terminal_new(term: *mut *mut c_void) -> i32;
    fn ghostty_terminal_free(term: *mut c_void);
    fn ghostty_render_state_new(alloc: *const c_void, state: *mut *mut c_void) -> i32;
    fn ghostty_render_state_update(state: *mut c_void, term: *mut c_void) -> i32;
    fn ghostty_render_state_begin_update(state: *mut c_void, term: *mut c_void) -> i32;
    fn ghostty_render_state_end_update(state: *mut c_void) -> i32;
    fn ghostty_render_state_free(state: *mut c_void);
    fn ghostty_free(ptr: *mut c_void);
}

fn main() {
    unsafe {
        println!("1: terminal_new");
        let mut term: *mut c_void = std::ptr::null_mut();
        let r = ghostty_terminal_new(&mut term);
        println!("   -> {} term={:?}", r, term);
        assert_eq!(r, 0, "terminal_new failed");

        println!("2: render_state_new");
        let mut rs: *mut c_void = std::ptr::null_mut();
        let r = ghostty_render_state_new(std::ptr::null(), &mut rs);
        println!("   -> {} rs={:?}", r, rs);
        assert_eq!(r, 0, "render_state_new failed");

        println!("3: render_state_begin_update");
        let r = ghostty_render_state_begin_update(rs, term);
        println!("   -> {}", r);

        println!("4: render_state_update");
        let r = ghostty_render_state_update(rs, term);
        println!("   -> {}", r);

        println!("5: render_state_end_update");
        let r = ghostty_render_state_end_update(rs);
        println!("   -> {}", r);

        println!("6: free render_state");
        ghostty_render_state_free(rs);
        println!("   -> freed");

        println!("7: free terminal");
        ghostty_terminal_free(term);
        println!("   -> freed");

        println!("PROBE4_DONE");
    }
}
