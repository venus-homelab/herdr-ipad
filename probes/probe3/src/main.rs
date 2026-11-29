// probe3: AtomicU64 runtime surface on armv7s-apple-ios (A6X)
// herdr's server leans on AtomicU64 (workspace.rs, terminal/id.rs, remote_bridge.rs).
// The repo has prior evidence that this device's 8-byte __atomic_* helper
// functions are untrustworthy; verify Rust's armv7 atomics are inlined LDREXD/
// STREXD and actually work under thread contention.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn main() {
    let a = AtomicU64::new(0xDEAD_BEEF_CAFE_F00Du64);

    // load/store round trip
    let v = a.load(Ordering::SeqCst);
    assert_eq!(v, 0xDEAD_BEEF_CAFE_F00D, "load round trip");
    a.store(42, Ordering::SeqCst);

    // RMW family
    assert_eq!(a.fetch_add(8, Ordering::SeqCst), 42);
    assert_eq!(a.fetch_max(100, Ordering::SeqCst), 50);
    assert_eq!(a.fetch_min(60, Ordering::SeqCst), 100);
    assert_eq!(a.swap(7, Ordering::SeqCst), 60);
    assert!(a.compare_exchange(7, 8, Ordering::SeqCst, Ordering::SeqCst).is_ok());
    assert!(a.compare_exchange(7, 9, Ordering::SeqCst, Ordering::SeqCst).is_err());
    println!("single-thread atomics OK (final={})", a.load(Ordering::SeqCst));

    // 4 threads hammering fetch_add: total must be exact
    let shared = Arc::new(AtomicU64::new(0));
    let mut handles = vec![];
    for _ in 0..4 {
        let s = Arc::clone(&shared);
        handles.push(thread::spawn(move || {
            for _ in 0..50_000 {
                s.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let total = shared.load(Ordering::SeqCst);
    assert_eq!(total, 200_000, "contended fetch_add lost updates");
    println!("contended fetch_add OK (total={})", total);

    // static counter too
    for _ in 0..1000 {
        COUNTER.fetch_add(3, Ordering::SeqCst);
    }
    assert_eq!(COUNTER.load(Ordering::SeqCst), 3000);
    println!("ALL_ATOMIC_PROBES_DONE");
}
