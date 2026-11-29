// probe5: pure-function FFI test (no allocation involved).
// If ghostty_unicode_codepoint_width crashes, zig code objects are
// fundamentally broken on this target; if it passes, the problem is in
// terminal_new's data-structure initialization.
extern "C" { fn ghostty_unicode_codepoint_width(cp: u32) -> u8; }

fn main() {
    unsafe {
        println!("1: unicode_codepoint_width('A')");
        let w = ghostty_unicode_codepoint_width('A' as u32);
        println!("   -> width={w} (expect 1)");
        let w2 = ghostty_unicode_codepoint_width('中' as u32);
        println!("   -> width('中')={w2} (expect 2)");
        println!("PROBE5_DONE");
    }
}
