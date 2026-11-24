#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLane {
    /// Non-deterministic human/cognitive text (:Ia.eHum., :Ia.Inq., :Ia.Inst., :Ia.Cont.)
    Cognitive,
    /// Deterministic machine control/telemetry (:Ia.eCon., ::System.*, :Ia.ZorroBridge.*)
    Control,
    /// Cryptographic node identity (:Ia.Registry.*)
    Registry,
    /// General structural block
    Structural,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBlock<'a> {
    /// Tag name without leading colons or trailing dot (e.g., "Ia.eHum" or "System.Context")
    pub tag: &'a str,
    /// Whether this is a `::System.` directive (true) or `:Tag.` block (false)
    pub is_system: bool,
    /// Quarantine lane classification
    pub lane: TextLane,
    /// Zero-copy slice of the inner payload between opening and closing tags
    pub body: &'a str,
}

pub fn classify_tag_lane(tag: &str) -> TextLane {
    if tag.starts_with("Ia.eCon")
        || tag.starts_with("System.")
        || tag.starts_with("Ia.Zorro")
        || tag.starts_with("ZorroV.")
        || tag.starts_with("Ia.Security.")
    {
        TextLane::Control
    } else if tag.starts_with("Ia.Registry") || tag.starts_with("Meta.") {
        TextLane::Registry
    } else if tag.starts_with("Ia.eHum")
        || tag.starts_with("Ia.Inst")
        || tag.starts_with("Ia.Inq")
        || tag.starts_with("Ia.Cont")
        || tag.starts_with("Human.")
    {
        TextLane::Cognitive
    } else {
        TextLane::Structural
    }
}

/// Zero-copy scanner for textual `:Tag.` ... `:eTag.` and `::Tag.` ... `:eTag.` blocks.
pub struct TextTagScanner<'a> {
    src: &'a str,
    cursor: usize,
}

impl<'a> TextTagScanner<'a> {
    pub const fn new(src: &'a str) -> Self {
        Self { src, cursor: 0 }
    }
}

impl<'a> Iterator for TextTagScanner<'a> {
    type Item = TextBlock<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor < self.src.len() {
            let remaining = &self.src[self.cursor..];
            let line_end = remaining.find('\n').unwrap_or(remaining.len());
            let line = &remaining[..line_end];
            let trimmed = line.trim();

            let advance = if line_end < remaining.len() {
                line_end + 1
            } else {
                line_end
            };

            // Check if line starts an opening tag (`:Tag.` or `::Tag.`), ignoring closing tags (`:e...`)
            let (is_system, after_colons) = if let Some(rest) = trimmed.strip_prefix("::") {
                (true, rest)
            } else if let Some(rest) = trimmed.strip_prefix(':') {
                if rest.starts_with('e')
                    && rest.as_bytes().get(1).map(|b| b.is_ascii_uppercase()).unwrap_or(false)
                {
                    self.cursor += advance;
                    continue;
                }
                (false, rest)
            } else {
                self.cursor += advance;
                continue;
            };

            // Tag token runs from after ':' up to the first whitespace or end of line, ending with '.'
            let token_end = after_colons
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(after_colons.len());
            let token = &after_colons[..token_end];

            let Some(tag_name) = token.strip_suffix('.') else {
                self.cursor += advance;
                continue;
            };
            if tag_name.is_empty() {
                self.cursor += advance;
                continue;
            }

            let body_start = self.cursor + advance;
            if body_start > self.src.len() {
                self.cursor = self.src.len();
                return None;
            }

            // Search line-by-line for matching closing tag `:e<tag_name>.`
            let mut search_pos = body_start;
            while search_pos <= self.src.len() {
                let tail = &self.src[search_pos..];
                if tail.is_empty() {
                    break;
                }
                let next_nl = tail.find('\n').unwrap_or(tail.len());
                let check_line = tail[..next_nl].trim();
                let step = if next_nl < tail.len() {
                    next_nl + 1
                } else {
                    next_nl
                };

                if let Some(after_close_prefix) = check_line.strip_prefix(":e") {
                    if let Some(rest_after_tag) = after_close_prefix.strip_prefix(tag_name) {
                        if rest_after_tag.starts_with('.') {
                            let body = self.src[body_start..search_pos].trim();
                            self.cursor = search_pos + step;
                            return Some(TextBlock {
                                tag: tag_name,
                                is_system,
                                lane: classify_tag_lane(tag_name),
                                body,
                            });
                        }
                    }
                }
                search_pos += step;
            }

            self.cursor += advance;
        }
        None
    }
}