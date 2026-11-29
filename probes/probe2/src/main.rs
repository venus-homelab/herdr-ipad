// probe2: herdr-server syscall surface on armv7s-apple-ios
// 1. openpty + fork/exec /bin/sh + read via master + TIOCSWINSZ
// 2. unix domain socket bind/listen/accept/connect (echo on a thread)
// 3. waitpid reap + kill sanity
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use libc::{ioctl, kill, openpty, waitpid};

extern "C" {
    fn fork() -> i32;
    fn setsid() -> i32;
    fn login_tty(fd: i32) -> i32;
    fn execl(path: *const i8, arg0: *const i8, ...) -> i32;
    fn _exit(code: i32) -> !;
}

fn main() {
    unsafe {
        // --- 1. PTY ---
        let mut m: i32 = -1;
        let mut s: i32 = -1;
        assert_eq!(
            openpty(&mut m, &mut s,
                    std::ptr::null_mut(),
                    std::ptr::null_mut::<libc::termios>(),
                    std::ptr::null_mut::<libc::winsize>()),
            0, "openpty");
        println!("1a openpty OK master={} slave={}", m, s);

        const TIOCSWINSZ: libc::c_ulong = 0x80087467;
        let ws = libc::winsize { ws_col: 80, ws_row: 24, ws_xpixel: 0, ws_ypixel: 0 };
        assert_eq!(ioctl(s, TIOCSWINSZ, &ws as *const libc::winsize), 0, "TIOCSWINSZ");
        println!("1b TIOCSWINSZ OK");

        let pid = fork();
        assert!(pid >= 0, "fork");
        if pid == 0 {
            setsid();
            login_tty(s);
            execl(b"/bin/sh\0".as_ptr() as *const i8,
                  b"sh\0".as_ptr() as *const i8,
                  b"-c\0".as_ptr() as *const i8,
                  b"echo PTY_CHILD_OK\0".as_ptr() as *const i8);
            _exit(127);
        }

        let mut got = String::new();
        let mut buf = [0u8; 64];
        for _ in 0..50 {
            let n = libc::read(m, buf.as_mut_ptr() as *mut libc::c_void, buf.len());
            if n > 0 {
                got.push_str(&String::from_utf8_lossy(&buf[..n as usize]));
                if got.contains("PTY_CHILD_OK") { break; }
            }
            thread::sleep(Duration::from_millis(100));
        }
        println!("1c pty child output: {}", got.trim());

        // --- 2. UDS roundtrip ---
        let path = "/var/mobile/tmp/rust-probe2.sock";
        let _ = std::fs::remove_file(path);
        let l = std::os::unix::net::UnixListener::bind(path).expect("uds bind");
        let t = thread::spawn(move || {
            let (c, _) = l.accept().expect("uds accept");
            let mut s2 = c;
            let mut b = [0u8; 16];
            let n = s2.read(&mut b).unwrap_or(0);
            let _ = s2.write_all(&b[..n]);
        });
        thread::sleep(Duration::from_millis(100));
        let mut cl = UnixStream::connect(path).expect("uds connect");
        cl.write_all(b"UDS_OK").unwrap();
        let mut b2 = [0u8; 16];
        let n = cl.read(&mut b2).unwrap_or(0);
        println!("2 uds echo: {}", String::from_utf8_lossy(&b2[..n]));
        t.join().unwrap();

        // --- 3. reap ---
        let mut st: i32 = 0;
        let w = waitpid(pid, &mut st, 0);
        println!("3 waitpid={} status={:#x}", w, st);
        kill(0, 0);
        println!("ALL_PROBES_DONE");
    }
}
