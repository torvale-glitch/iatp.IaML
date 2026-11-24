#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McfgItemRef<'a> {
    pub label: &'a str,
    pub shortcut: Option<&'a str>,
    pub action_type: &'a str,
    pub action_value: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McfgEvent<'a> {
    ProfileIdentity(&'a str),
    Menu(&'a str),
    Item(McfgItemRef<'a>),
}

/// Zero-copy line-by-line parser for Amiga EdHT-inspired `.mcfg` menu configuration files.
pub struct McfgScanner<'a> {
    lines: core::str::Lines<'a>,
    pending_label: Option<&'a str>,
    pending_shortcut: Option<&'a str>,
}

impl<'a> McfgScanner<'a> {
    pub fn new(src: &'a str) -> Self {
        Self {
            lines: src.lines(),
            pending_label: None,
            pending_shortcut: None,
        }
    }
}

impl<'a> Iterator for McfgScanner<'a> {
    type Item = McfgEvent<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        for raw_line in self.lines.by_ref() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }

            if let Some(rest) = line.strip_prefix(":Profile.Identity.") {
                if let Some(id) = extract_quoted(rest) {
                    return Some(McfgEvent::ProfileIdentity(id));
                }
            } else if let Some(rest) = line.strip_prefix(":Menu.") {
                self.pending_label = None;
                self.pending_shortcut = None;
                if let Some(name) = extract_quoted(rest) {
                    return Some(McfgEvent::Menu(name));
                }
            } else if let Some(rest) = line.strip_prefix(":Item.") {
                self.pending_label = extract_quoted(rest);
                self.pending_shortcut = None;
            } else if let Some(rest) = line.strip_prefix(":Shortcut.") {
                self.pending_shortcut = extract_quoted(rest);
            } else if let Some(rest) = line.strip_prefix(":Action.") {
                let arrow_pos = rest.find("->")?;
                let action_part = rest[arrow_pos + 2..].trim();
                let after_colon = action_part.strip_prefix(':')?;
                let dot_pos = after_colon.find('.')?;
                let action_type = &after_colon[..dot_pos];
                let action_value = extract_quoted(&after_colon[dot_pos + 1..]).unwrap_or("");

                if let Some(label) = self.pending_label.take() {
                    let shortcut = self.pending_shortcut.take();
                    return Some(McfgEvent::Item(McfgItemRef {
                        label,
                        shortcut,
                        action_type,
                        action_value,
                    }));
                }
            }
        }
        None
    }
}

fn extract_quoted(s: &str) -> Option<&str> {
    let start = s.find('"')? + 1;
    let end = s[start..].find('"')? + start;
    Some(&s[start..end])
}