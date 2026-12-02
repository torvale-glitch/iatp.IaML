pub const CHUNK_7KB_LIMIT: usize = 7_168;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThoughtKind {
    /// Assertion or imperative instruction -> :Ia.Inst. ... :eIa.Inst.
    Instruction,
    /// Question or clarification -> :Ia.Inq. ... :eIa.Inq.
    Inquiry,
    /// Clause continuation or list item -> :Ia.Cont. ... :eIa.Cont.
    Continuation,
    /// Pre-tagged IaML line passed through untouched
    NativeTag,
}

impl ThoughtKind {
    pub const fn open_tag(self) -> &'static str {
        match self {
            ThoughtKind::Instruction => ":Ia.Inst.",
            ThoughtKind::Inquiry => ":Ia.Inq.",
            ThoughtKind::Continuation => ":Ia.Cont.",
            ThoughtKind::NativeTag => "",
        }
    }

    pub const fn close_tag(self) -> &'static str {
        match self {
            ThoughtKind::Instruction => ":eIa.Inst.",
            ThoughtKind::Inquiry => ":eIa.Inq.",
            ThoughtKind::Continuation => ":eIa.Cont.",
            ThoughtKind::NativeTag => "",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ThoughtKind::Instruction => "[Task: Inst]",
            ThoughtKind::Inquiry => "[Query: Inq]",
            ThoughtKind::Continuation => "[Cont: Clause]",
            ThoughtKind::NativeTag => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThoughtUnit<'a> {
    pub kind: ThoughtKind,
    pub text: &'a str,
}

/// Returns true if the input already contains a top-level ::System.Context. or :IaML.Doc.Head. wrapper.
pub fn is_already_wrapped(input: &str) -> bool {
    input.contains("::System.Context.") || input.contains(":IaML.Doc.Head.")
}

/// Zero-allocation stateful ePar Thought-Unit iterator (kept for backwards compatibility).
pub struct EparChunker<'a> {
    src: &'a str,
    cursor: usize,
}

impl<'a> EparChunker<'a> {
    pub const fn new(src: &'a str) -> Self {
        Self { src, cursor: 0 }
    }
}

impl<'a> Iterator for EparChunker<'a> {
    type Item = ThoughtUnit<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor < self.src.len() {
            let rem = &self.src[self.cursor..];
            let trimmed_start = rem.trim_start_matches([' ', '\t', '\r', '\n']);
            let skipped = rem.len() - trimmed_start.len();
            self.cursor += skipped;

            if self.cursor >= self.src.len() {
                return None;
            }

            let line_rem = &self.src[self.cursor..];
            let line_end = line_rem.find('\n').unwrap_or(line_rem.len());
            let current_line = &line_rem[..line_end];

            if current_line.trim_start().starts_with(':') {
                let text = current_line.trim();
                self.cursor += if line_end < line_rem.len() {
                    line_end + 1
                } else {
                    line_end
                };
                if !text.is_empty() {
                    return Some(ThoughtUnit {
                        kind: ThoughtKind::NativeTag,
                        text,
                    });
                }
                continue;
            }

            let bytes = current_line.as_bytes();
            let mut i = 0;
            let mut in_quotes = false;
            let mut bracket_depth: usize = 0;
            let mut in_uri = false;

            while i < bytes.len() {
                let b = bytes[i];

                if b == b'"' {
                    in_quotes = !in_quotes;
                    i += 1;
                    continue;
                }
                if !in_quotes {
                    if b == b'[' {
                        bracket_depth += 1;
                        i += 1;
                        continue;
                    } else if b == b']' && bracket_depth > 0 {
                        bracket_depth -= 1;
                        i += 1;
                        continue;
                    }
                }

                if in_uri {
                    if b.is_ascii_whitespace() {
                        in_uri = false;
                    } else {
                        i += 1;
                        continue;
                    }
                } else if current_line.is_char_boundary(i) && current_line[i..].starts_with("://") {
                    in_uri = true;
                    i += 3;
                    continue;
                }

                if !in_quotes && bracket_depth == 0 {
                    let at_word_end = i + 1 >= bytes.len() || bytes[i + 1].is_ascii_whitespace();

                    if (b == b'?' || b == b'!') && at_word_end {
                        let chunk = current_line[..=i].trim();
                        self.cursor += i + 1;
                        let kind = if b == b'?' {
                            ThoughtKind::Inquiry
                        } else {
                            ThoughtKind::Instruction
                        };
                        return Some(ThoughtUnit { kind, text: chunk });
                    }

                    if (b == b',' || b == b';') && at_word_end {
                        let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
                        let next_digit = i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
                        if !(prev_digit && next_digit) {
                            let chunk = current_line[..=i].trim();
                            self.cursor += i + 1;
                            return Some(ThoughtUnit {
                                kind: ThoughtKind::Continuation,
                                text: chunk,
                            });
                        }
                    }

                    if b == b'.' && at_word_end {
                        let prev_dot = i > 0 && bytes[i - 1] == b'.';
                        let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
                        if !prev_dot && !prev_digit && !is_abbreviation_before_dot(current_line, i) {
                            let chunk = current_line[..=i].trim();
                            self.cursor += i + 1;
                            let kind = if chunk.starts_with('(') || chunk.ends_with(')') {
                                ThoughtKind::Inquiry
                            } else {
                                ThoughtKind::Instruction
                            };
                            return Some(ThoughtUnit { kind, text: chunk });
                        }
                    }
                }

                i += 1;
            }

            let chunk = current_line.trim();
            self.cursor += if line_end < line_rem.len() {
                line_end + 1
            } else {
                line_end
            };
            if !chunk.is_empty() {
                let kind = if chunk.ends_with('?') || chunk.starts_with('(') {
                    ThoughtKind::Inquiry
                } else if chunk.ends_with('-') || chunk.ends_with(',') {
                    ThoughtKind::Continuation
                } else {
                    ThoughtKind::Instruction
                };
                return Some(ThoughtUnit { kind, text: chunk });
            }
        }
        None
    }
}

fn is_abbreviation_before_dot(line: &str, dot_idx: usize) -> bool {
    let prefix = &line[..dot_idx];
    let word_start = prefix
        .rfind(|c: char| c.is_ascii_whitespace() || c == '(' || c == '"')
        .map(|idx| idx + 1)
        .unwrap_or(0);
    let word = &prefix[word_start..];
    if word.is_empty() {
        return true;
    }
    if word.len() == 1 && word.as_bytes()[0].is_ascii_uppercase() {
        return true;
    }
    const ABBREVS: &[&str] = &[
        "Dr", "Mr", "Mrs", "Ms", "Prof", "Inc", "Ltd", "Co", "St", "vs", "eg", "ie", "etc",
    ];
    ABBREVS.iter().any(|a| a.eq_ignore_ascii_case(word))
}

#[cfg(feature = "alloc")]
extern crate alloc;

/// Splits text cleanly at paragraph (\n\n) or line (\n) boundaries so each chunk is <= max_bytes.
#[cfg(feature = "alloc")]
pub fn split_into_7kb_slices<'a>(text: &'a str, max_bytes: usize) -> alloc::vec::Vec<&'a str> {
    use alloc::vec::Vec;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.len() <= max_bytes {
        return alloc::vec![trimmed];
    }

    let mut chunks = Vec::new();
    let mut start = 0;
    while start < trimmed.len() {
        let rem = &trimmed[start..];
        let rem_trimmed = rem.trim_start_matches(['\r', '\n']);
        start += rem.len() - rem_trimmed.len();
        if start >= trimmed.len() {
            break;
        }

        let slice = &trimmed[start..];
        if slice.len() <= max_bytes {
            chunks.push(slice.trim_end());
            break;
        }

        // Find largest valid UTF-8 index <= max_bytes
        let mut limit = max_bytes;
        while limit > 0 && !slice.is_char_boundary(limit) {
            limit -= 1;
        }
        let window = &slice[..limit];

        // Prefer paragraph boundary, then newline, then whitespace, else hard UTF-8 boundary
        let split_at = window
            .rfind("\n\n")
            .map(|idx| idx + 2)
            .or_else(|| window.rfind('\n').map(|idx| idx + 1))
            .or_else(|| window.rfind(char::is_whitespace).map(|idx| idx + 1))
            .unwrap_or(limit.max(1));

        let piece = slice[..split_at].trim_end();
        if !piece.is_empty() {
            chunks.push(piece);
        }
        start += split_at;
    }
    chunks
}

#[cfg(feature = "alloc")]
fn emit_7kb_chunks(out: &mut alloc::string::String, text: &str, indent: &str) {
    use core::fmt::Write;
    let slices = split_into_7kb_slices(text, CHUNK_7KB_LIMIT);
    let total = slices.len();
    for (idx, chunk) in slices.into_iter().enumerate() {
        if !out.is_empty() {
            out.push('\n');
        }
        let _ = write!(
            out,
            "{}:Ia.7kbChunk. Part=\"{}/{}\" Bytes=\"{}\"\n",
            indent,
            idx + 1,
            total,
            chunk.len()
        );
        for line in chunk.lines() {
            let _ = write!(out, "{}  {}\n", indent, line);
        }
        let _ = write!(out, "{}:eIa.7kbChunk.", indent);
    }
}

/// Unified ePar formatter for both "ePar in Place" and outbound model dispatch:
/// - Preserves :Ia.Inst., :Ia.eHum., :Ia.eCon. blocks atomically (no sentence/clause splitting)
/// - Chunks :Payload. blocks or raw prose > 7,168 bytes into :Ia.7kbChunk. ... :eIa.7kbChunk.
#[cfg(feature = "alloc")]
pub fn format_epar_document(raw_input: &str, target_model: &str, date_iso: &str) -> alloc::string::String {
    use alloc::string::String;
    use core::fmt::Write;

    let mut body = String::new();
    let mut prose_buf = String::new();
    let mut active_atomic_close: Option<&'static str> = None;
    let mut in_payload = false;
    let mut payload_buf = String::new();

    let flush_prose = |buf: &mut String, out: &mut String| {
        let trimmed = buf.trim();
        if trimmed.is_empty() {
            buf.clear();
            return;
        }
        if trimmed.len() > CHUNK_7KB_LIMIT {
            emit_7kb_chunks(out, trimmed, "    ");
        } else {
            if !out.is_empty() {
                out.push('\n');
            }
            let _ = write!(out, "    :Ia.Inst.\n");
            for line in trimmed.lines() {
                let _ = write!(out, "      {}\n", line);
            }
            let _ = write!(out, "    :eIa.Inst.");
        }
        buf.clear();
    };

    for raw_line in raw_input.lines() {
        let trimmed = raw_line.trim();

        // Inside :Payload. ... :ePayload.
        if in_payload {
            if trimmed == ":ePayload." {
                let p_trimmed = payload_buf.trim();
                if p_trimmed.len() > CHUNK_7KB_LIMIT {
                    emit_7kb_chunks(&mut body, p_trimmed, "      ");
                } else if !p_trimmed.is_empty() {
                    for line in p_trimmed.lines() {
                        if !body.is_empty() {
                            body.push('\n');
                        }
                        let _ = write!(body, "      {}", line);
                    }
                }
                if !body.is_empty() {
                    body.push('\n');
                }
                let _ = write!(body, "    :ePayload.");
                payload_buf.clear();
                in_payload = false;
            } else {
                if !payload_buf.is_empty() {
                    payload_buf.push('\n');
                }
                payload_buf.push_str(raw_line);
            }
            continue;
        }

        // Inside an atomic block (:Ia.Inst., :Ia.eHum., :Ia.eCon.)
        if let Some(close_tag) = active_atomic_close {
            if !body.is_empty() {
                body.push('\n');
            }
            let _ = write!(body, "    {}", raw_line);
            if trimmed == close_tag {
                active_atomic_close = None;
            }
            continue;
        }

        // Entering :Payload.
        if trimmed == ":Payload." || trimmed.starts_with(":Payload. ") {
            flush_prose(&mut prose_buf, &mut body);
            if !body.is_empty() {
                body.push('\n');
            }
            let _ = write!(body, "    {}", trimmed);
            in_payload = true;
            payload_buf.clear();
            continue;
        }

        // Entering an atomic block
        if trimmed == ":Ia.Inst." || trimmed.starts_with(":Ia.Inst. ") {
            flush_prose(&mut prose_buf, &mut body);
            if !body.is_empty() {
                body.push('\n');
            }
            let _ = write!(body, "    {}", raw_line);
            active_atomic_close = Some(":eIa.Inst.");
            continue;
        }
        if trimmed == ":Ia.eHum." || trimmed.starts_with(":Ia.eHum. ") {
            flush_prose(&mut prose_buf, &mut body);
            if !body.is_empty() {
                body.push('\n');
            }
            let _ = write!(body, "    {}", raw_line);
            active_atomic_close = Some(":eIa.eHum.");
            continue;
        }
        if trimmed == ":Ia.eCon." || trimmed.starts_with(":Ia.eCon. ") {
            flush_prose(&mut prose_buf, &mut body);
            if !body.is_empty() {
                body.push('\n');
            }
            let _ = write!(body, "    {}", raw_line);
            active_atomic_close = Some(":eIa.eCon.");
            continue;
        }

        // Any other native IaML tag line (e.g. :IaML.Document., :eIaML.Document.)
        if trimmed.starts_with(':') {
            flush_prose(&mut prose_buf, &mut body);
            if !body.is_empty() {
                body.push('\n');
            }
            let _ = write!(body, "    {}", trimmed);
            continue;
        }

        // Accumulate plain prose lines (preserve blank lines for paragraph splitting)
        if !prose_buf.is_empty() {
            prose_buf.push('\n');
        }
        prose_buf.push_str(raw_line);
    }

    // Flush any unclosed payload or trailing prose
    if in_payload {
        let p_trimmed = payload_buf.trim();
        if !p_trimmed.is_empty() {
            emit_7kb_chunks(&mut body, p_trimmed, "      ");
        }
        if !body.is_empty() {
            body.push('\n');
        }
        let _ = write!(body, "    :ePayload.");
    }
    flush_prose(&mut prose_buf, &mut body);

    if is_already_wrapped(raw_input) {
        return body;
    }

    let mut out = String::with_capacity(body.len() + 256);
    let _ = write!(
        out,
        "::System.Context.\n  :IaML.Doc.Head.\n    Title: \"ePar Thought-Unit Stream\"\n    Configuration: [Precision: High, Mode: Operating, TargetModel: \"{}\"]\n    Date: \"{}\"\n  :eIaML.Doc.Head.\n\n  :IaML.Doc.Body.\n{}\n  :eIaML.Doc.Body.\n:eSystem.Context.",
        target_model, date_iso, body
    );
    out
}