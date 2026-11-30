//! What the GPU tests share: memory an atlas can be made over, and a
//! seeded generator.

#![allow(dead_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};

/// Zeroed memory on a 16 KiB boundary, as a buffer over it needs.
pub struct Aligned {
    ptr: *mut u8,
    layout: Layout,
}

impl Aligned {
    pub fn new(len: usize) -> Aligned {
        let layout = Layout::from_size_align(len, 16384).unwrap();
        // SAFETY: the layout has a non-zero size
        let ptr = unsafe { alloc_zeroed(layout) };
        assert!(!ptr.is_null());
        Aligned { ptr, layout }
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `layout.size()` bytes are allocated at `ptr`
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.layout.size()) }
    }

    pub fn ptr(&self) -> *const u8 {
        self.ptr
    }

    pub fn len(&self) -> usize {
        self.layout.size()
    }
}

impl Drop for Aligned {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout
        unsafe { dealloc(self.ptr, self.layout) }
    }
}

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    /// Mostly ordinary values, sometimes the edges of the range.
    pub fn f32_in(&mut self, lo: f32, hi: f32) -> f32 {
        match self.below(16) {
            0 => lo,
            1 => hi,
            2 => 0.0,
            _ => lo + (hi - lo) * (self.below(1 << 20) as f32 / (1 << 20) as f32),
        }
    }
}
