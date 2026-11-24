use crate::frame::BurstHeader;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardError {
    MaxHopsExceeded { hops: u16, limit: u16 },
    RecursiveCycleDetected { stream_id: u32, route_hash: u64, count: u8 },
}

/// Transport-layer deterministic cycle counter (Dodo Guard)
/// Terminates connections exhibiting unbounded recursive agent loops on a stream/causal chain
pub struct DodoGuard {
    max_hops: u16,
    max_identical_cycles: u8,
    last_stream_id: u32,
    last_route_hash: u64,
    consecutive_hits: u8,
}

impl DodoGuard {
    pub const fn new(max_hops: u16, max_identical_cycles: u8) -> Self {
        Self {
            max_hops,
            max_identical_cycles,
            last_stream_id: 0,
            last_route_hash: 0,
            consecutive_hits: 0,
        }
    }

    /// Evaluates incoming frame metadata BEFORE allocating payload buffers
    pub fn inspect(&mut self, header: &BurstHeader, route_hash: u64) -> Result<(), GuardError> {
        if header.cycle_hop > self.max_hops {
            return Err(GuardError::MaxHopsExceeded {
                hops: header.cycle_hop,
                limit: self.max_hops,
            });
        }

        if route_hash != 0
            && header.stream_id == self.last_stream_id
            && route_hash == self.last_route_hash
        {
            self.consecutive_hits = self.consecutive_hits.saturating_add(1);
            if self.consecutive_hits >= self.max_identical_cycles {
                return Err(GuardError::RecursiveCycleDetected {
                    stream_id: header.stream_id,
                    route_hash,
                    count: self.consecutive_hits,
                });
            }
        } else {
            self.last_stream_id = header.stream_id;
            self.last_route_hash = route_hash;
            self.consecutive_hits = 1;
        }

        Ok(())
    }
}

/// Fast FNV-1a 64-bit hash for zero-allocation :Ia.auto. route fingerprinting
#[inline]
pub fn fnv1a_route_hash(auto_target: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in auto_target {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}