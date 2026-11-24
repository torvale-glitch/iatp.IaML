use std::sync::atomic::{AtomicU64, Ordering};

/// Lightweight hardware / accelerator state synchronization clock (:Ia.cop.)
pub struct CopClock {
    epoch: AtomicU64,
}

impl CopClock {
    pub const fn new(initial: u64) -> Self {
        Self {
            epoch: AtomicU64::new(initial),
        }
    }

    #[inline]
    pub fn tick(&self) -> u64 {
        self.epoch.fetch_add(1, Ordering::AcqRel) + 1
    }

    #[inline]
    pub fn current(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }
}