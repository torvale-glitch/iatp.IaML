use crate::tags::Lane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarantineError {
    /// Attempted to execute or route a quarantined :Ia.eHum. span as a control directive
    ControlPromotionDenied,
}

/// Zero-copy view into an incoming Burst Frame payload
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneSpan<'a> {
    pub lane: Lane,
    pub tag_key: &'a [u8],   // e.g., b"mcp.tools/call" or b"a2a.task.artifact"
    pub payload: &'a [u8],   // Borrowed directly from NIC/socket ring buffer
    pub quarantined: bool,   // True for :Ia.eHum. and external untrusted parts
}

impl<'a> LaneSpan<'a> {
    /// Safely extracts the payload ONLY if it is verified non-quarantined control/machine data
    #[inline]
    pub fn as_control_directive(&self) -> Result<&'a [u8], QuarantineError> {
        if self.quarantined || self.lane == Lane::Human {
            Err(QuarantineError::ControlPromotionDenied)
        } else {
            Ok(self.payload)
        }
    }
}