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

/// Zero-allocation stateful ePar Thought-Unit iterator.
/// Splits natural language at genuine sentence/clause boundaries while protecting:
/// - Lines starting with `:` or `::`
/// - `iatp://`, `http://`, `https://` URIs
/// - Decimal numbers (`0.843`, `v1.2`) and ellipses (`...`)
/// - Common abbreviations (`Dr.`, `Mr.`, `Mrs.`, `Ms.`, `Prof.`, `Inc.`, `Ltd.`, `eg.`, `ie.`, `vs.`)
/// - Quoted strings `"..."` and bracketed blocks `[...]`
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

            // Security guard: lines starting with ':' or '::' are native IaML tags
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

            // Scan within current line for next structural boundary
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
                } else if current_line.is_char_boundary(i) && current_line.is_char_boundary(i) && current_line[i..].starts_with("://") {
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
                        // Do not split numbers like 1,000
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
                        // Protect ellipses (`..` / `...`), decimals (`0.843`), and abbreviations (`Dr.`, `Inc.`)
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

            // End of line without explicit punctuation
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
    // Single capital initial (e.g., "A. Barker")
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

#[cfg(feature = "alloc")]
pub fn format_epar_document(raw_input: &str, target_model: &str, date_iso: &str) -> alloc::string::String {
    use alloc::string::String;
    use core::fmt::Write;

    let mut body = String::new();
    for unit in EparChunker::new(raw_input) {
        if !body.is_empty() {
            body.push('\n');
        }
        if unit.kind == ThoughtKind::NativeTag {
            let _ = write!(body, "    {}", unit.text);
        } else {
            let _ = write!(
                body,
                "    {} {}\n      {}\n    {}",
                unit.kind.open_tag(),
                unit.kind.label(),
                unit.text,
                unit.kind.close_tag()
            );
        }
    }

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