//! Per-frame bump allocator.
//!
//! Transient data (formatted strings, scratch lists, render commands) is allocated from one
//! arena that is reset once per frame. After the first few frames the arena owns enough memory
//! for a whole frame, so steady-state frames perform **no heap allocation or deallocation at all**:
//! allocating is a pointer bump and `reset` is O(1).
//!
//! Safety comes from the borrow checker: everything handed out borrows the arena, and `reset`
//! needs `&mut self`, so no reference can outlive the frame it was allocated in. Only `Copy`
//! values are accepted because the arena never runs destructors.
//!
//! Built on `bumpalo` (see `docs/adr/0005-bumpalo.md`); this module contains no `unsafe`.

use std::fmt::{self, Write};

use bumpalo::collections::String as BumpString;
use bumpalo::Bump;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaStats {
    /// Bytes handed out during the previous frame (including space wasted by growing strings).
    pub last_frame_bytes: usize,
    /// Largest `last_frame_bytes` seen so far. Size initial capacity from this.
    pub peak_bytes: usize,
    /// Memory the arena currently owns from the system allocator.
    pub capacity_bytes: usize,
}

pub struct FrameArena {
    bump: Bump,
    last_frame_bytes: usize,
    peak_bytes: usize,
}

impl FrameArena {
    pub fn new() -> Self {
        Self { bump: Bump::new(), last_frame_bytes: 0, peak_bytes: 0 }
    }

    /// Pre-sizes the arena so even the first frame allocates nothing from the heap.
    pub fn with_capacity(bytes: usize) -> Self {
        Self { bump: Bump::with_capacity(bytes), last_frame_bytes: 0, peak_bytes: 0 }
    }

    /// Ends the frame: invalidates everything allocated from this arena and keeps its memory for
    /// reuse. Requires exclusive access, so the compiler rejects any reference still alive.
    pub fn reset(&mut self) {
        self.last_frame_bytes = self.bump.iter_allocated_chunks().map(<[_]>::len).sum();
        self.peak_bytes = self.peak_bytes.max(self.last_frame_bytes);
        self.bump.reset();
    }

    pub fn alloc<T: Copy>(&self, value: T) -> &mut T {
        self.bump.alloc(value)
    }

    pub fn alloc_slice<T: Copy>(&self, source: &[T]) -> &mut [T] {
        self.bump.alloc_slice_copy(source)
    }

    pub fn alloc_slice_fill<T: Copy>(&self, len: usize, value: T) -> &mut [T] {
        self.bump.alloc_slice_fill_copy(len, value)
    }

    pub fn str(&self, text: &str) -> &str {
        self.bump.alloc_str(text)
    }

    /// Formats straight into the arena: `arena.fmt(format_args!("{:.1} ms", ms))`, the
    /// allocation-free replacement for `format!` in per-frame code. If a `Display` implementation
    /// returns an error, the text written so far is returned.
    pub fn fmt(&self, args: fmt::Arguments<'_>) -> &str {
        let mut text = BumpString::new_in(&self.bump);
        let _ = text.write_fmt(args);
        text.into_bump_str()
    }

    pub fn stats(&self) -> ArenaStats {
        ArenaStats {
            last_frame_bytes: self.last_frame_bytes,
            peak_bytes: self.peak_bytes,
            capacity_bytes: self.bump.allocated_bytes(),
        }
    }
}

impl Default for FrameArena {
    fn default() -> Self {
        Self::new()
    }
}
