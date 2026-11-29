//! perf-240g: a small persistent worker pool for the palette build's per-character posing.
//!
//! `run(n, f)` calls `f(i, slot)` once for every item `i` in `0..n`, spread over the calling
//! thread (slot 0) and up to `workers()` pool threads (slots 1..). Items are claimed one at a
//! time from a shared counter, so the caller works the list itself from the first item: a
//! worker that wakes late only takes what is left, and with no workers (or `NF_POSE_THREADS=0`)
//! this is a plain loop. `run` returns only after every thread has left `f`, so `f` may borrow
//! the caller's data. Each item must be independent of the others and of which thread runs it —
//! the caller gives each slot its own scratch.
//!
//! The pool threads park on a condvar between jobs (no spinning while the game is idle).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, OnceLock};

/// The most slots a caller must provide scratch for (the caller's own slot 0 included).
pub const MAX_SLOTS: usize = 8;

type Job = dyn Fn(usize, usize) + Sync;

struct Pool {
    workers: usize,
    /// Bumped per job; a worker runs each generation at most once.
    gen: AtomicU64,
    /// The job's item count and the next unclaimed item.
    n: AtomicUsize,
    next: AtomicUsize,
    /// Set by the caller once it has no more items to claim; a worker that enters after it does
    /// not touch the job.
    closed: AtomicBool,
    /// Workers inside the current job (between their entry check and their exit).
    active: AtomicUsize,
    /// The current job, lifetime-erased; valid while `closed` is false.
    job: Mutex<Option<&'static Job>>,
    park: Mutex<u64>,
    wake: Condvar,
}

fn pool() -> &'static Pool {
    static P: OnceLock<&'static Pool> = OnceLock::new();
    P.get_or_init(|| {
        let workers = std::env::var("NF_POSE_THREADS").ok().and_then(|v| v.parse::<usize>().ok())
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()) / 6)
            .min(MAX_SLOTS - 1).min(3);
        let p: &'static Pool = Box::leak(Box::new(Pool {
            workers, gen: AtomicU64::new(0), n: AtomicUsize::new(0), next: AtomicUsize::new(0),
            closed: AtomicBool::new(true), active: AtomicUsize::new(0), job: Mutex::new(None),
            park: Mutex::new(0), wake: Condvar::new(),
        }));
        for slot in 1..=workers {
            std::thread::Builder::new().name(format!("nf-pose-{slot}")).spawn(move || worker(p, slot)).expect("pose worker");
        }
        p
    })
}

/// The pool threads in use (0 = `run` is a plain loop on the caller).
pub fn workers() -> usize { pool().workers }

fn worker(p: &'static Pool, slot: usize) {
    let mut seen = 0u64;
    loop {
        {
            let mut g = p.park.lock().unwrap();
            while *g == seen { g = p.wake.wait(g).unwrap(); }
            seen = *g;
        }
        p.active.fetch_add(1, SeqCst);
        // Leaves `active` on every path, a panic in `f` included (the caller's wait would spin forever).
        let _leave = Leave(&p.active);
        if p.closed.load(SeqCst) || p.gen.load(SeqCst) != seen { continue; }
        let job = *p.job.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = job {
            let n = p.n.load(SeqCst);
            loop {
                let i = p.next.fetch_add(1, SeqCst);
                if i >= n { break; }
                f(i, slot);
            }
        }
    }
}

/// Run `f(i, slot)` for every `i` in `0..n` (see the module doc). Not re-entrant: `f` must not
/// call `run`.
pub fn run<'a>(n: usize, f: &'a (dyn Fn(usize, usize) + Sync + 'a)) {
    let p = pool();
    if p.workers == 0 || n < 2 {
        for i in 0..n { f(i, 0); }
        return;
    }
    // One job at a time: the pool has a single job slot / counter, so two threads calling `run` at
    // once (two scenes in one process — the test harness runs tests in parallel) overwrote each
    // other's job and skipped items ("every pose item ran"). The game drives it from one render
    // thread, so the lock is uncontended there. `f` never calls `run` (no re-entry).
    static RUN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = RUN.lock().unwrap_or_else(|e| e.into_inner());
    // Closes the job and waits for the workers on every way out, a panic in `f` on this thread included: an
    // unwinding caller frees what `f` borrows, so no worker may still be running it (a use after free, an
    // access violation rather than a panic report).
    let _close = Close(p);
    // SAFETY: the reference is published only between here and the wait below; `closed` turns
    // true before the wait, a worker checks it (SeqCst, after announcing itself in `active`)
    // before reading the job, and the wait holds until every announced worker has left `f`.
    let erased: &'static Job = unsafe { std::mem::transmute::<&'a (dyn Fn(usize, usize) + Sync + 'a), &'static Job>(f) };
    *p.job.lock().unwrap_or_else(|e| e.into_inner()) = Some(erased);
    p.n.store(n, SeqCst);
    p.next.store(0, SeqCst);
    p.closed.store(false, SeqCst);
    let gen = p.gen.fetch_add(1, SeqCst) + 1;
    { let mut g = p.park.lock().unwrap_or_else(|e| e.into_inner()); *g = gen; }
    p.wake.notify_all();
    loop {
        let i = p.next.fetch_add(1, SeqCst);
        if i >= n { break; }
        f(i, 0);
    }
}

/// Drop guard: the caller's end of a job (see `run`).
struct Close(&'static Pool);
impl Drop for Close {
    fn drop(&mut self) {
        let p = self.0;
        // No item is claimed after this (a worker past its entry check stops at its next claim).
        p.next.store(usize::MAX / 2, SeqCst);
        p.closed.store(true, SeqCst);
        while p.active.load(SeqCst) != 0 { std::hint::spin_loop(); }
        *p.job.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Drop guard: a worker's exit from a job.
struct Leave<'a>(&'a AtomicUsize);
impl Drop for Leave<'_> { fn drop(&mut self) { self.0.fetch_sub(1, SeqCst); } }

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic in `f` on the calling thread must still close the job and wait for the workers before the
    /// borrowed data goes: the old code left the job published (a dangling reference the workers kept
    /// calling while the caller unwound).
    #[test]
    fn a_panicking_item_closes_the_job_before_unwinding() {
        let p = pool();
        let data: Vec<u64> = (0..4096).collect();
        let ran = AtomicUsize::new(0);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let f = |i: usize, slot: usize| {
                if slot == 0 && i > 0 { panic!("item {i} on the caller"); }
                ran.fetch_add(data[i] as usize & 1, SeqCst);
                std::thread::sleep(std::time::Duration::from_micros(50));
            };
            run(data.len(), &f);
        }));
        assert!(r.is_err(), "the panic reaches the caller");
        assert!(p.job.lock().unwrap_or_else(|e| e.into_inner()).is_none(), "the job is withdrawn");
        assert!(p.closed.load(SeqCst), "the job is closed");
        assert_eq!(p.active.load(SeqCst), 0, "no worker is still inside the job");
        // The pool still works afterwards.
        let n = AtomicUsize::new(0);
        run(64, &|_, _| { n.fetch_add(1, SeqCst); });
        assert_eq!(n.load(SeqCst), 64);
    }
}
