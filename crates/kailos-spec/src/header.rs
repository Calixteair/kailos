//! Front matter (`---` fenced `key: value` lines) of specs, plans and ADRs.
//! Hand parsed: the format is a strict subset of YAML, one scalar per line,
//! with an optional trailing ` # comment`.

/// One `key: value` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Key as written.
    pub key: String,
    /// Value without its trailing comment, trimmed.
    pub value: String,
    /// 1-based line of the entry.
    pub line: usize,
}

/// A parsed header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Entries in file order.
    pub entries: Vec<Entry>,
}

/// A malformed header: the line to report and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderError {
    /// 1-based line.
    pub line: usize,
    /// Actionable message.
    pub message: String,
}

impl HeaderError {
    fn at(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl Header {
    /// First entry named `key`.
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// Value of `key`, if present.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.get(key).map(|e| e.value.as_str())
    }
}

/// Drop a trailing ` # comment` (a `#` preceded by whitespace) and trim.
fn strip_comment(raw: &str) -> &str {
    let cut = raw
        .char_indices()
        .find(|&(i, c)| c == '#' && raw[..i].ends_with([' ', '\t']))
        .map_or(raw.len(), |(i, _)| i);
    raw[..cut].trim()
}

fn parse_entry(line: &str, number: usize) -> Result<Entry, HeaderError> {
    let Some((key, raw)) = line.split_once(':') else {
        return Err(HeaderError::at(
            number,
            format!("expected `key: value`, found `{line}`"),
        ));
    };
    let valid_key = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '_' || c == '-');
    if !valid_key {
        return Err(HeaderError::at(
            number,
            format!("`{key}` is not a valid header key"),
        ));
    }
    Ok(Entry {
        key: key.to_owned(),
        value: strip_comment(raw).to_owned(),
        line: number,
    })
}

/// Parse the header at the top of `text`.
pub fn parse(text: &str) -> Result<Header, HeaderError> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, "---")) => {}
        _ => {
            return Err(HeaderError::at(
                1,
                "the file must start with a `---` header",
            ));
        }
    }
    let mut entries = Vec::new();
    for (index, line) in lines {
        if line == "---" {
            return Ok(Header { entries });
        }
        entries.push(parse_entry(line, index + 1)?);
    }
    Err(HeaderError::at(
        1,
        "the header is not closed by a second `---` line",
    ))
}

/// Problems with the key set: duplicates, unknown keys, missing keys.
/// Returns `(line, message)` pairs; missing keys are reported on line 1.
pub fn check_keys(header: &Header, allowed: &[&str]) -> Vec<(usize, String)> {
    let mut problems = Vec::new();
    for (i, entry) in header.entries.iter().enumerate() {
        if !allowed.contains(&entry.key.as_str()) {
            problems.push((entry.line, format!("unknown header key `{}`", entry.key)));
        } else if header.entries[..i].iter().any(|e| e.key == entry.key) {
            problems.push((entry.line, format!("duplicate header key `{}`", entry.key)));
        }
    }
    for key in allowed {
        if header.get(key).is_none() {
            problems.push((1, format!("missing header key `{key}`")));
        }
    }
    problems
}

/// Parse `[a, b]` or `[]` into its items.
pub fn parse_list(value: &str) -> Option<Vec<String>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let items: Vec<String> = inner.split(',').map(|s| s.trim().to_owned()).collect();
    items.iter().all(|s| !s.is_empty()).then_some(items)
}

/// Parse `PREFIX` + four digits (`SPEC-0007`, `ADR-0003`) into the number.
pub fn parse_ref(value: &str, prefix: &str) -> Option<u32> {
    let digits = value.strip_prefix(prefix)?;
    if digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// True for a plausible GitHub handle (letters, digits, inner hyphens).
pub fn is_handle(value: &str) -> bool {
    let ok_len = (1..=39).contains(&value.len());
    let ok_chars = value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok_len && ok_chars && !value.starts_with('-') && !value.ends_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0002/AC-5
    #[test]
    fn parses_values_and_trailing_comments() {
        let h = parse("---\nid: SPEC-0001\nstatus: draft   # a | b\nadrs: []\n---\nbody").unwrap();
        assert_eq!(h.value("id"), Some("SPEC-0001"));
        assert_eq!(h.value("status"), Some("draft"));
        assert_eq!(h.get("adrs").map(|e| e.line), Some(4));
    }

    // verifies: SPEC-0002/AC-5
    #[test]
    fn reports_the_line_of_a_malformed_entry() {
        let err = parse("---\nid: SPEC-0001\nbroken line\n---\n").unwrap_err();
        assert_eq!(err.line, 3);
        assert!(parse("no header\n").is_err());
        assert!(parse("---\nid: x\n").is_err());
    }

    // verifies: SPEC-0002/AC-5
    #[test]
    fn key_set_problems_are_listed() {
        let h = parse("---\nid: a\nid: b\nextra: c\n---\n").unwrap();
        let problems = check_keys(&h, &["id", "status"]);
        let texts: Vec<&str> = problems.iter().map(|(_, m)| m.as_str()).collect();
        assert_eq!(problems[0].0, 3);
        assert!(texts.iter().any(|m| m.contains("duplicate")));
        assert!(texts.iter().any(|m| m.contains("unknown")));
        assert!(
            texts
                .iter()
                .any(|m| m.contains("missing header key `status`"))
        );
    }

    // verifies: SPEC-0002/AC-5
    #[test]
    fn lists_refs_and_handles() {
        assert_eq!(parse_list("[]"), Some(vec![]));
        assert_eq!(parse_list("[A-1, B]"), Some(vec!["A-1".into(), "B".into()]));
        assert_eq!(parse_list("[a,,b]"), None);
        assert_eq!(parse_list("a"), None);
        assert_eq!(parse_ref("SPEC-0007", "SPEC-"), Some(7));
        assert_eq!(parse_ref("SPEC-7", "SPEC-"), None);
        assert!(is_handle("calixteair") && !is_handle("-x") && !is_handle("A B"));
    }
}
