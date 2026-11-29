fn main() {
    println!("hello from rust armv7s-ios");
    // libc smoke: getpid via libc crate-free direct extern
    extern "C" { fn getpid() -> i32; }
    unsafe { println!("pid={}", getpid()); }
}
