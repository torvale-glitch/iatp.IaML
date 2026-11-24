/// Strict memory-partition lanes defined in draft-barker-iaml-syntax-00
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Identity = 0x01, // :Ia.Identity. - Cryptographic/node identity
    Control  = 0x02, // :Ia.eCon.     - Deterministic machine directives
    Human    = 0x03, // :Ia.eHum.     - Quarantined non-deterministic natural language
    Cop      = 0x04, // :Ia.cop.      - Hardware / accelerator state sync
    Auto     = 0x05, // :Ia.auto.     - Service/tool capability addressing
}

impl Lane {
    /// Matches a literal IaML prefix slice (without the trailing sub-tag)
    #[inline]
    pub fn from_prefix(prefix: &[u8]) -> Option<Self> {
        match prefix {
            b":Ia.Identity." => Some(Lane::Identity),
            b":Ia.eCon."     => Some(Lane::Control),
            b":Ia.eHum."     => Some(Lane::Human),
            b":Ia.cop."      => Some(Lane::Cop),
            b":Ia.auto."     => Some(Lane::Auto),
            _                => None,
        }
    }

    /// Returns true if payloads in this lane must be quarantined from control execution
    #[inline]
    pub const fn is_untrusted_by_default(self) -> bool {
        matches!(self, Lane::Human)
    }
}