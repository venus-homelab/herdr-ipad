// probe7: replicate the server's client-attach FFI sequence with the
// official NULL-allocator convention (as herdr's lib.rs does):
//   terminal_new(NULL, ..) -> feed shell output -> render_state_new(NULL, ..)
//   -> render_state_update(rs, term) -> render_state_free(rs)
use std::os::raw::c_void;

extern "C" {
    fn ghostty_terminal_new(alloc: *const c_void, term: *mut *mut c_void, cols: u16, rows: u16) -> i32;
    fn ghostty_terminal_free(alloc: *const c_void, term: *mut c_void);
    // feed: write bytes into the terminal (as if from the pty)
    fn ghostty_terminal_feed(term: *mut c_void, bytes: *const u8, len: usize) -> i32;
    fn ghostty_render_state_new(alloc: *const c_void, state: *mut *mut c_void) -> i32;
    fn ghostty_render_state_update(state: *mut c_void, term: *mut c_void) -> i32;
    fn ghostty_render_state_free(state: *mut c_void);
}

fn main() {
    unsafe {
        println!("1: terminal_new(NULL, 104x39)");
        let mut term: *mut c_void = std::ptr::null_mut();
        let r = ghostty_terminal_new(std::ptr::null(), &mut term, 104, 39);
        println!("   -> rc={r}");
        if r != 0 { println!("ABORT at 1"); return; }

        println!("2: feed a burst of ANSI text (like a shell banner)");
        let out = b"\x1b[2J\x1b[Hhostname: ipad\r\n$ \x1b[?2004h";
        let r = ghostty_terminal_feed(term, out.as_ptr(), out.len());
        println!("   -> rc={r}");

        println!("3: render_state_new(NULL)");
        let mut rs: *mut c_void = std::ptr::null_mut();
        let r = ghostty_render_state_new(std::ptr::null(), &mut rs);
        println!("   -> rc={r}");
        if r != 0 { println!("ABORT at 3"); return; }

        println!("4: render_state_update(rs, term)");
        let r = ghostty_render_state_update(rs, term);
        println!("   -> rc={r}");

        println!("5: render_state_free(rs)");
        ghostty_render_state_free(rs);
        println!("   -> freed");

        println!("6: terminal_free");
        ghostty_terminal_free(std::ptr::null(), term);
        println!("   -> freed");
        println!("PROBE7_DONE");
    }
}
