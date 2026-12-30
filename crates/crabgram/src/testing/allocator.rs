use core::{
    alloc::{self, GlobalAlloc},
    cell::Cell,
    fmt,
};
use std::{
    alloc::System,
    backtrace::{Backtrace, BacktraceStatus},
    thread,
};

#[cfg(doc)]
use super::Rig;

thread_local! {
    static HEAP_OPERATIONS: Cell<Option<usize>> = const { Cell::new(None) };
    static FIRST_OPERATION: Cell<Option<Backtrace>> = const { Cell::new(None) };
}

/// Make it the `#[global_allocator]` of the tests: without it a [`Rig`] fails, unless it has
/// [`Rig::without_heap_check`].
#[derive(Clone, Copy, Debug)]
pub struct CountingAllocator;

impl CountingAllocator {
    fn count() {
        let Some(count) = HEAP_OPERATIONS.take() else {
            return;
        };

        // A panic holds the lock that a capture takes.
        if count == 0 && !thread::panicking() {
            // Allocates too, which goes uncounted while the count is taken.
            FIRST_OPERATION.set(Some(Backtrace::capture()));
        }

        HEAP_OPERATIONS.set(Some(count + 1));
    }
}

// SAFETY: every call goes on to `System` unchanged, and `count` does not unwind.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: alloc::Layout) -> *mut u8 {
        Self::count();
        // SAFETY: the caller keeps the same contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: alloc::Layout) -> *mut u8 {
        Self::count();
        // SAFETY: as in `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: alloc::Layout) {
        Self::count();
        // SAFETY: `ptr` came from `System` through this allocator, with `layout`.
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: alloc::Layout, new_size: usize) -> *mut u8 {
        Self::count();
        // SAFETY: as in `dealloc`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

pub(super) struct HeapUse {
    pub operations: usize,
    first: Option<Backtrace>,
}

impl fmt::Display for HeapUse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "allocated, reallocated or freed {} times; it must not touch the heap: allocate in \
             `Plugin::new`",
            self.operations
        )?;

        match &self.first {
            Some(first) => write!(f, ". The first time was at:\n{first}"),
            None => write!(f, ". RUST_BACKTRACE=1 shows where"),
        }
    }
}

pub(super) fn heap_use(operations: impl FnOnce()) -> HeapUse {
    HEAP_OPERATIONS.set(Some(0));
    operations();

    HeapUse {
        operations: HEAP_OPERATIONS.take().unwrap_or_default(),
        first: FIRST_OPERATION
            .take()
            .filter(|first| first.status() == BacktraceStatus::Captured),
    }
}

pub(super) fn counts_the_heap() -> bool {
    heap_use(|| drop(core::hint::black_box(Box::new(0_u8)))).operations > 0
}
