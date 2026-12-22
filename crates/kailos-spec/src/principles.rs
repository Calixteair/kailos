//! The numbered principles of `AGENTS.md` and its amendment log (AC-9).
//!
//! Sections 1 to 10 (`## N.` or `## Nb.`) hold the principles. In them every
//! top-level list item is a principle `- **C-n** text`, and every other line
//! (headings, paragraphs after a blank line, nested lists, tables, code)
//! belongs to the preceding principle, or to the section when none precedes.
//! Changing any of it needs a new row in the amendment log; section 11 and
//! the rest of the file are prose and are not covered.

use std::collections::BTreeMap;

use crate::markdown::strip_comments;
use crate::report::Finding;

/// Repository path of the file that carries the principles.
pub const AGENTS_PATH: &str = "AGENTS.md";

/// Highest section number that holds principles.
const LAST_PRINCIPLE_SECTION: u32 = 10;

/// A principle: the bullet `- **C-n** text` and everything up to the next item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principle {
    /// The `n` of `C-n`.
    pub number: u32,
    /// 1-based line of the bullet.
    pub line: usize,
    /// Text after the ID with the lines that belong to it, whitespace normalised.
    pub text: String,
}

/// A numbered section: its heading and the text before its first principle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// `1`, `1b`, `10`…
    pub label: String,
    /// 1-based line of the heading.
    pub line: usize,
    /// Heading text, whitespace normalised.
    pub heading: String,
    /// Lines before the first principle, whitespace normalised.
    pub preamble: String,
}

/// What `AGENTS.md` holds: principles, numbered sections and the amendment log rows.
#[derive(Debug, Default)]
pub struct Document {
    /// Principles in file order (duplicates kept).
    pub principles: Vec<Principle>,
    /// Numbered sections in file order.
    pub sections: Vec<Section>,
    /// Lines of top-level list items of a numbered section that carry no ID.
    pub unnumbered: Vec<usize>,
    /// Rows of the table under `## Amendment log`, whitespace normalised,
    /// header and separator rows excluded, rows inside HTML comments skipped.
    pub log_rows: Vec<String>,
    /// Line of the `## Amendment log` heading, 1 when absent.
    pub log_line: usize,
}

/// Collapse every run of whitespace into one space.
fn normalise(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `- **C-n** rest` → `(n, rest)`.
fn parse_bullet(line: &str) -> Option<(u32, &str)> {
    let rest = line.strip_prefix("- **C-")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = rest[digits.len()..].strip_prefix("** ")?;
    Some((digits.parse().ok()?, after))
}

/// A top-level list item: `- `, `* `, `+ ` or `1. ` at the start of the line.
fn is_list_item(line: &str) -> bool {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let bullet = line.starts_with(['-', '*', '+']) && line[1..].starts_with(' ');
    bullet || (digits > 0 && line[digits..].starts_with(". "))
}

/// A table row that carries data (not the header, not the `|---|` separator).
fn is_log_row(line: &str, seen_header: bool) -> bool {
    let trimmed = line.trim();
    let separator = trimmed.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    trimmed.starts_with('|') && !separator && seen_header
}

/// The label of a heading `N. Title` or `Nb. Title` with N from 1 to 10.
fn section_label(heading: &str) -> Option<String> {
    let digits: String = heading.chars().take_while(char::is_ascii_digit).collect();
    let number: u32 = digits.parse().ok()?;
    let rest = &heading[digits.len()..];
    let (suffix, rest) = match rest.chars().next() {
        Some(c) if c.is_ascii_lowercase() => (Some(c), &rest[1..]),
        _ => (None, rest),
    };
    let ok = (1..=LAST_PRINCIPLE_SECTION).contains(&number) && rest.starts_with('.');
    ok.then(|| format!("{number}{}", suffix.map(String::from).unwrap_or_default()))
}

/// Who owns the lines that are not list items.
#[derive(Clone, Copy)]
enum Owner {
    /// The preamble of the last section.
    Section,
    /// The last principle.
    Principle,
}

/// Line-by-line state of the parse.
#[derive(Default)]
struct Parser {
    doc: Document,
    in_comment: bool,
    in_fence: bool,
    in_log: bool,
    seen_header: bool,
    numbered: bool,
    owner: Option<Owner>,
}

impl Parser {
    fn line(&mut self, number: usize, raw: &str) {
        let visible = strip_comments(raw, &mut self.in_comment);
        if let Some(heading) = visible.strip_prefix("## ").filter(|_| !self.in_fence) {
            self.heading(number, heading);
        } else if self.in_log && visible.trim_start().starts_with('|') {
            if is_log_row(&visible, self.seen_header) {
                self.doc.log_rows.push(normalise(&visible));
            }
            self.seen_header = true;
        } else {
            self.body(number, raw, &visible);
        }
    }

    fn heading(&mut self, number: usize, heading: &str) {
        self.in_log = heading.trim() == "Amendment log";
        if self.in_log {
            self.doc.log_line = number;
        }
        let label = section_label(heading.trim());
        self.numbered = label.is_some();
        self.owner = label.map(|label| {
            self.doc.sections.push(Section {
                label,
                line: number,
                heading: normalise(heading),
                preamble: String::new(),
            });
            Owner::Section
        });
    }

    /// A list item starts a principle; anything else extends the owner.
    fn body(&mut self, number: usize, raw: &str, visible: &str) {
        let fence =
            visible.trim_start().starts_with("```") || visible.trim_start().starts_with("~~~");
        let item = !self.in_fence && !fence && is_list_item(visible);
        if item {
            self.item(number, visible);
        } else if let Some(owner) = self.owner {
            self.extend(owner, raw);
        }
        if fence {
            self.in_fence = !self.in_fence;
        }
    }

    fn item(&mut self, number: usize, visible: &str) {
        if let Some((id, rest)) = parse_bullet(visible) {
            self.doc.principles.push(Principle {
                number: id,
                line: number,
                text: normalise(rest),
            });
            self.owner = Some(Owner::Principle);
        } else if self.numbered {
            self.doc.unnumbered.push(number);
            self.owner = None;
        }
    }

    fn extend(&mut self, owner: Owner, raw: &str) {
        let target = match owner {
            Owner::Section => self.doc.sections.last_mut().map(|s| &mut s.preamble),
            Owner::Principle => self.doc.principles.last_mut().map(|p| &mut p.text),
        };
        if let Some(text) = target {
            *text = normalise(&format!("{text} {raw}"));
        }
    }
}

/// Parse the text of `AGENTS.md`.
pub fn parse(text: &str) -> Document {
    let mut parser = Parser {
        doc: Document {
            log_line: 1,
            ..Document::default()
        },
        ..Parser::default()
    };
    for (index, line) in text.lines().enumerate() {
        parser.line(index + 1, line);
    }
    parser.doc
}

/// Items of numbered sections that carry no `**C-n**` ID (rule, always an
/// error, with or without `--base`).
pub fn unnumbered(doc: &Document) -> Vec<Finding> {
    let next = doc.principles.iter().map(|p| p.number).max().unwrap_or(0) + 1;
    doc.unnumbered
        .iter()
        .map(|line| {
            Finding::new(
                AGENTS_PATH,
                *line,
                "principle",
                format!(
                    "list item of a numbered section without a principle ID: write `- **C-n** text` (next free number: C-{next}); other text belongs to the principle above it"
                ),
            )
        })
        .collect()
}

/// Principle IDs used more than once (rule, always an error, with or without `--base`).
pub fn duplicates(doc: &Document) -> Vec<Finding> {
    let mut first: BTreeMap<u32, usize> = BTreeMap::new();
    let mut findings = Vec::new();
    for principle in &doc.principles {
        match first.get(&principle.number) {
            Some(line) => findings.push(Finding::new(
                AGENTS_PATH,
                principle.line,
                "principle",
                format!(
                    "C-{} is used twice (first at line {line}): every principle has one stable ID",
                    principle.number
                ),
            )),
            None => {
                first.insert(principle.number, principle.line);
            }
        }
    }
    findings
}

/// First text of each ID, as a map.
fn by_id(doc: &Document) -> BTreeMap<u32, &Principle> {
    let mut map = BTreeMap::new();
    for principle in &doc.principles {
        map.entry(principle.number).or_insert(principle);
    }
    map
}

/// Log rows of `base` that are missing from `now` (append only).
fn lost_rows<'a>(base: &'a Document, now: &Document) -> Vec<&'a String> {
    let mut remaining = now.log_rows.clone();
    let mut lost = Vec::new();
    for row in &base.log_rows {
        match remaining.iter().position(|r| r == row) {
            Some(i) => {
                remaining.swap_remove(i);
            }
            None => lost.push(row),
        }
    }
    lost
}

/// A difference between the base and the working tree: what it concerns,
/// the line to report at, and what happened to it.
type Difference = (String, usize, &'static str);

/// Changed, removed or added principles, with the line to report them at.
fn principle_differences(base: &Document, now: &Document) -> Vec<Difference> {
    let (old, new) = (by_id(base), by_id(now));
    let mut out = Vec::new();
    for (number, principle) in &new {
        let what = match old.get(number) {
            None => "added",
            Some(before) if before.text != principle.text => "changed",
            Some(_) => continue,
        };
        out.push((format!("C-{number}"), principle.line, what));
    }
    for number in old.keys().filter(|n| !new.contains_key(n)) {
        out.push((format!("C-{number}"), now.log_line, "removed"));
    }
    out
}

/// Numbered sections added, removed, renamed, or whose own text changed;
/// the order of sections does not matter.
fn section_differences(base: &Document, now: &Document) -> Vec<Difference> {
    let find = |doc: &'_ Document, label: &str| -> Option<Section> {
        doc.sections.iter().find(|s| s.label == label).cloned()
    };
    let mut out = Vec::new();
    for section in &now.sections {
        let what = match find(base, &section.label) {
            None => "added",
            Some(before) if before.heading != section.heading => "renamed",
            Some(before) if before.preamble != section.preamble => "changed",
            Some(_) => continue,
        };
        out.push((format!("section {}", section.label), section.line, what));
    }
    for section in base
        .sections
        .iter()
        .filter(|s| find(now, &s.label).is_none())
    {
        out.push((
            format!("section {}", section.label),
            now.log_line,
            "removed",
        ));
    }
    out
}

/// Every difference, in a stable order.
fn differences(base: &Document, now: &Document) -> Vec<Difference> {
    let mut out = principle_differences(base, now);
    out.extend(section_differences(base, now));
    out.sort();
    out
}

/// Findings for edited or removed log rows.
fn lost_row_findings(lost: &[&String], now: &Document) -> Vec<Finding> {
    lost.iter()
        .map(|row| {
            Finding::new(
                AGENTS_PATH,
                now.log_line,
                "principle",
                format!(
                    "amendment log row edited or removed (the log is append only): {}",
                    crate::report::clean_short(row, 60)
                ),
            )
        })
        .collect()
}

/// Compare the principles of `base` with the current ones (AC-9): each
/// change needs a new amendment row, and existing rows are never edited.
/// A base without any principle ID (the change that introduces them) needs a
/// new row only.
pub fn compare(base: &Document, now: &Document) -> Vec<Finding> {
    let lost = lost_rows(base, now);
    let mut findings = lost_row_findings(&lost, now);
    let new_rows = (now.log_rows.len() + lost.len()).saturating_sub(base.log_rows.len());
    if new_rows > 0 {
        return findings;
    }
    if base.principles.is_empty() {
        if !now.principles.is_empty() {
            findings.push(Finding::new(
                AGENTS_PATH,
                now.log_line,
                "principle",
                "principle IDs introduced without a row in the Amendment log",
            ));
        }
        return findings;
    }
    findings.extend(differences(base, now).into_iter().map(|(what, line, how)| {
        Finding::new(
            AGENTS_PATH,
            line,
            "principle",
            format!("{what} {how} without a new row in the Amendment log"),
        )
    }));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "# T\n\n## 1. A\n- **C-1** First rule\n  wrapped here.\n- **C-2** Second.\n\n## Amendment log\n| Date | Change | Reason |\n|---|---|---|\n| 2026-01-01 | Initial | — |\n";

    // verifies: SPEC-0002/AC-9
    #[test]
    fn parses_bullets_wrapped_lines_and_log() {
        let doc = parse(BASE);
        assert_eq!(doc.principles.len(), 2);
        assert_eq!(doc.principles[0].text, "First rule wrapped here.");
        assert_eq!(doc.log_rows, ["| 2026-01-01 | Initial | — |"]);
        assert_eq!(doc.log_line, 8);
    }

    // verifies: SPEC-0002/AC-9
    #[test]
    fn whitespace_changes_are_not_changes() {
        let reflowed = BASE.replace("First rule\n  wrapped here.", "First   rule wrapped\nhere.");
        assert!(compare(&parse(BASE), &parse(&reflowed)).is_empty());
    }

    // verifies: SPEC-0002/AC-9
    #[test]
    fn duplicates_are_found() {
        let doc = parse(&format!("{BASE}\n- **C-1** again\n"));
        assert_eq!(duplicates(&doc).len(), 1);
    }
}
