use crate::quarantine::LaneSpan;
use crate::tags::Lane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    MalformedTagHeader,
    UnknownLanePrefix,
    TruncatedPayload,
}

/// Single-pass O(n) Edge Parser (ePar)
/// Wire record format per segment:
/// [tag_len: u16 BE][payload_len: u32 BE][full_tag: tag_len bytes][payload: payload_len bytes]
/// where `full_tag` starts with `:Ia.<Lane>.<tag_key>`
pub struct EdgeParser {
    strict_quarantine: bool,
}

impl EdgeParser {
    pub const fn new(strict_quarantine: bool) -> Self {
        Self { strict_quarantine }
    }

    /// Scans `frame_bytes` in one linear pass with zero heap allocations.
    pub fn scan<'a>(&self, frame_bytes: &'a [u8]) -> SpanIter<'a> {
        SpanIter {
            buf: frame_bytes,
            cursor: 0,
            strict_quarantine: self.strict_quarantine,
        }
    }
}

pub struct SpanIter<'a> {
    buf: &'a [u8],
    cursor: usize,
    strict_quarantine: bool,
}

impl<'a> Iterator for SpanIter<'a> {
    type Item = Result<LaneSpan<'a>, ParseError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.cursor >= self.buf.len() {
            return None;
        }

        // 1. Read 6-byte segment header (2-byte tag_len + 4-byte payload_len)
        if self.cursor + 6 > self.buf.len() {
            self.cursor = self.buf.len();
            return Some(Err(ParseError::MalformedTagHeader));
        }

        let tag_len = u16::from_be_bytes([self.buf[self.cursor], self.buf[self.cursor + 1]]) as usize;
        let payload_len = u32::from_be_bytes([
            self.buf[self.cursor + 2],
            self.buf[self.cursor + 3],
            self.buf[self.cursor + 4],
            self.buf[self.cursor + 5],
        ]) as usize;
        self.cursor += 6;

        // 2. Bounds check tag + payload in one step
        if self.cursor + tag_len + payload_len > self.buf.len() {
            self.cursor = self.buf.len();
            return Some(Err(ParseError::TruncatedPayload));
        }

        let full_tag = &self.buf[self.cursor..self.cursor + tag_len];
        self.cursor += tag_len;

        let payload = &self.buf[self.cursor..self.cursor + payload_len];
        self.cursor += payload_len;

        // 3. Linear prefix match for `:Ia.<Lane>.`
        let (lane, tag_key) = match split_iaml_tag(full_tag) {
            Some(parts) => parts,
            None => return Some(Err(ParseError::UnknownLanePrefix)),
        };

        let quarantined = if self.strict_quarantine {
            lane.is_untrusted_by_default()
        } else {
            false
        };

        Some(Ok(LaneSpan {
            lane,
            tag_key,
            payload,
            quarantined,
        }))
    }
}

/// Splits `:Ia.auto.mcp.tools/call` into `(Lane::Auto, b"mcp.tools/call")` in O(1) comparisons
#[inline]
fn split_iaml_tag(tag: &[u8]) -> Option<(Lane, &[u8])> {
    const PREFIXES: &[(&[u8], Lane)] = &[
        (b":Ia.Identity.", Lane::Identity),
        (b":Ia.eCon.",     Lane::Control),
        (b":Ia.eHum.",     Lane::Human),
        (b":Ia.cop.",      Lane::Cop),
        (b":Ia.auto.",     Lane::Auto),
    ];

    for &(prefix, lane) in PREFIXES {
        if tag.starts_with(prefix) {
            return Some((lane, &tag[prefix.len()..]));
        }
    }
    None
}