use std::hint::black_box;

use engine_memory::{thread_alloc_count, MemoryStats};

#[test]
fn counts_allocations_of_the_calling_thread() {
    let before = thread_alloc_count();
    let v: Vec<u64> = black_box(Vec::with_capacity(1000));
    let boxed = black_box(Box::new(7u32));
    let after = thread_alloc_count();
    assert!(after - before >= 2, "expected at least two allocations, saw {}", after - before);
    drop((v, boxed));
}

#[test]
fn frees_and_stack_work_do_not_count() {
    let v: Vec<u64> = black_box(Vec::with_capacity(64));
    let before = thread_alloc_count();
    drop(v);
    let sum: u64 = (0..1000u64).map(black_box).sum();
    black_box(sum);
    assert_eq!(thread_alloc_count() - before, 0);
}

#[test]
fn other_threads_do_not_disturb_the_count() {
    let before = thread_alloc_count();
    let worker = std::thread::spawn(|| {
        let start = thread_alloc_count();
        let boxes: Vec<Box<u64>> = (0..2000u64).map(|i| black_box(Box::new(i))).collect();
        black_box(&boxes);
        thread_alloc_count() - start
    });
    let worker_allocs = worker.join().unwrap();
    let mine = thread_alloc_count() - before;
    assert!(worker_allocs >= 2000, "worker saw {worker_allocs}");
    assert!(mine < 200, "spawning/joining must not look like 2000 allocations here, saw {mine}");
}

#[test]
fn global_counters_track_live_bytes() {
    let before = MemoryStats::now().heap_bytes;
    let block = black_box(vec![0u8; 1 << 20]);
    assert!(MemoryStats::now().heap_bytes >= before + (1 << 20) - 4096);
    drop(block);
}
