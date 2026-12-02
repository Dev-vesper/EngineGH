use std::hint::black_box;

use engine_memory::{thread_alloc_count, FrameArena};

/// Heap allocations made by the calling thread while `f` runs.
fn allocs_during(f: impl FnOnce()) -> usize {
    let before = thread_alloc_count();
    f();
    thread_alloc_count() - before
}

/// A representative frame: formatted text, a scratch slice and a small struct.
fn typical_frame(arena: &mut FrameArena) {
    let text = arena.fmt(format_args!("frame {} value {:.3} name {}", 42, 1.2345, "arena"));
    let scratch = arena.alloc_slice_fill(1000, 0.0f32);
    scratch[0] = 1.0;
    let small = arena.alloc([1u32; 16]);
    black_box((text, &*scratch, &*small));
    arena.reset();
}

#[test]
fn steady_state_frames_do_not_touch_the_heap() {
    let mut arena = FrameArena::with_capacity(64 * 1024);
    for _ in 0..3 {
        typical_frame(&mut arena); // warm-up
    }
    let allocs = allocs_during(|| {
        for _ in 0..200 {
            typical_frame(&mut arena);
        }
    });
    assert_eq!(allocs, 0, "200 frames must perform zero heap allocations");
}

#[test]
fn format_through_the_heap_allocates_and_the_arena_does_not() {
    let mut arena = FrameArena::with_capacity(4096);
    arena.reset();
    let heap = allocs_during(|| {
        for i in 0..10 {
            black_box(format!("value {i}"));
        }
    });
    let arena_allocs = allocs_during(|| {
        for i in 0..10 {
            black_box(arena.fmt(format_args!("value {i}")));
        }
    });
    assert!(heap >= 10, "format! allocates every time (saw {heap})");
    assert_eq!(arena_allocs, 0);
}

#[test]
fn memory_grows_once_for_a_big_frame_and_is_then_reused() {
    let mut arena = FrameArena::new();
    let big = |arena: &mut FrameArena| {
        black_box(arena.alloc_slice_fill(200_000, 1u8));
        arena.reset();
    };
    arena.alloc_slice_fill(1000, 0u8);
    arena.reset();
    big(&mut arena); // grows
    big(&mut arena); // may still settle
    let allocs = allocs_during(|| {
        for _ in 0..50 {
            big(&mut arena);
        }
    });
    assert_eq!(allocs, 0, "after growing, the same workload must reuse the arena's memory");
    assert!(arena.stats().capacity_bytes >= 200_000);
}

#[test]
fn allocations_do_not_alias_and_keep_their_contents() {
    let arena = FrameArena::new();
    let a = arena.alloc_slice_fill(100, 0xAAu8);
    let b = arena.alloc_slice(&[1u32, 2, 3, 4]);
    let c = arena.str("hello");
    let d = arena.alloc(0x1122_3344_5566_7788u64);
    let e = arena.fmt(format_args!("{}-{}", "x", 99));
    // Write after all allocations exist, then verify nothing overlapped.
    a.fill(0x55);
    *d += 1;
    assert!(a.iter().all(|&v| v == 0x55));
    assert_eq!(b, &[1, 2, 3, 4]);
    assert_eq!(c, "hello");
    assert_eq!(*d, 0x1122_3344_5566_7789);
    assert_eq!(e, "x-99");
}

#[test]
fn allocations_are_aligned_for_their_type() {
    let arena = FrameArena::new();
    arena.alloc(1u8); // misalign the bump pointer on purpose
    let wide = arena.alloc(1u64);
    let float = arena.alloc_slice(&[1.0f64, 2.0]);
    assert_eq!(wide as *const u64 as usize % std::mem::align_of::<u64>(), 0);
    assert_eq!(float.as_ptr() as usize % std::mem::align_of::<f64>(), 0);
}

#[test]
fn long_and_unicode_text_is_not_truncated() {
    let arena = FrameArena::new();
    let long = "پ".repeat(5000);
    let formatted = arena.fmt(format_args!("{long}|{}", "end"));
    assert_eq!(formatted.chars().count(), 5004);
    assert!(formatted.ends_with("پ|end"));
    assert_eq!(arena.str(""), "");
    assert_eq!(arena.fmt(format_args!("")), "");
}

#[test]
fn stats_track_the_previous_frame_and_the_peak() {
    let mut arena = FrameArena::with_capacity(1024);
    assert_eq!(arena.stats().last_frame_bytes, 0);

    arena.alloc_slice_fill(1000, 0u8);
    arena.reset();
    let small = arena.stats();
    assert!(small.last_frame_bytes >= 1000);

    arena.alloc_slice_fill(5000, 0u8);
    arena.reset();
    let big = arena.stats();
    assert!(big.last_frame_bytes >= 5000);
    assert_eq!(big.peak_bytes, big.last_frame_bytes);

    arena.alloc_slice_fill(10, 0u8);
    arena.reset();
    let after = arena.stats();
    assert!(after.last_frame_bytes < big.last_frame_bytes, "last frame shrinks");
    assert_eq!(after.peak_bytes, big.peak_bytes, "peak does not");
    assert!(after.capacity_bytes > 0);
}
