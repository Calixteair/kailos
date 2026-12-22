//! Spec directories: header, acceptance criteria and the plan's verification rows.

use std::collections::BTreeSet;

use crate::error::Result;
use crate::header::{self, Header, HeaderError};
use crate::repo::Repo;

/// A numbered acceptance criterion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Criterion {
    /// The `n` of `AC-n`.
    pub number: u32,
    /// 1-based line where the item starts.
    pub line: usize,
    /// Text after the dash, continuation lines joined by single spaces.
    pub text: String,
}

/// A row of the plan's `## Verification` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationRow {
    /// Criteria the first cell names (`AC-1`, `AC-1, AC-2`, `AC-1 to AC-3`).
    pub numbers: Vec<u32>,
    /// 1-based line of the row.
    pub line: usize,
    /// The verification cell (third column), possibly empty.
    pub verification: String,
}

/// A path or pattern named in a plan's `## Files touched` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFile {
    /// The backticked text, braces and globs unexpanded.
    pub pattern: String,
    /// 1-based line of the table row.
    pub line: usize,
}

/// The `plan.md` of a spec.
#[derive(Debug)]
pub struct Plan {
    /// Repository-relative path.
    pub path: String,
    /// Parsed header.
    pub header: std::result::Result<Header, HeaderError>,
    /// Rows of the verification table.
    pub rows: Vec<VerificationRow>,
    /// Paths and patterns of the `## Files touched` table.
    pub files: Vec<ListedFile>,
}

/// A spec directory `specs/NNNN-slug/`.
#[derive(Debug)]
pub struct Spec {
    /// Number from the directory name.
    pub number: u32,
    /// `specs/NNNN-slug/spec.md`.
    pub path: String,
    /// Parsed header (an error when the file is missing).
    pub header: std::result::Result<Header, HeaderError>,
    /// Well-formed criterion items.
    pub criteria: Vec<Criterion>,
    /// Malformed `- **AC-` items: `(line, message)`.
    pub malformed: Vec<(usize, String)>,
    /// Line of the `## Acceptance criteria` heading, if any.
    pub criteria_heading: Option<usize>,
    /// The plan, when `plan.md` exists.
    pub plan: Option<Plan>,
}

/// Numbers of the specs and ADRs that exist, for reference checks.
#[derive(Debug, Default)]
pub struct Index {
    /// Spec numbers.
    pub specs: BTreeSet<u32>,
    /// ADR numbers.
    pub adrs: BTreeSet<u32>,
}

impl Spec {
    /// Directory of the spec.
    pub fn dir(&self) -> &str {
        self.path.trim_end_matches("/spec.md")
    }

    /// Header value, when the header parsed.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.header.as_ref().ok()?.value(key)
    }

    /// ADR numbers listed in `adrs`.
    pub fn adr_refs(&self) -> Vec<u32> {
        self.value("adrs")
            .and_then(header::parse_list)
            .unwrap_or_default()
            .iter()
            .filter_map(|r| header::parse_ref(r, "ADR-"))
            .collect()
    }
}

/// Split a `NNNN-slug` name into its number.
pub fn number_of(name: &str) -> Option<u32> {
    let (digits, slug) = name.split_once('-')?;
    let ok = digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit());
    (ok && !slug.is_empty()).then(|| digits.parse().ok())?
}

/// Which files a load may see: all of them, or only a sorted list (the files
/// known to git).
#[derive(Clone, Copy)]
struct Visible<'a>(Option<&'a [String]>);

impl Visible<'_> {
    fn file(self, path: &str) -> bool {
        self.0
            .is_none_or(|files| files.binary_search_by(|f| f.as_str().cmp(path)).is_ok())
    }

    fn dir(self, dir: &str) -> bool {
        let prefix = format!("{dir}/");
        self.0
            .is_none_or(|files| files.iter().any(|f| f.starts_with(&prefix)))
    }

    fn read(self, repo: &Repo, path: &str) -> Result<Option<String>> {
        if self.file(path) {
            repo.read_opt(path)
        } else {
            Ok(None)
        }
    }
}

/// Load every `specs/NNNN-*/` directory, sorted by number.
pub fn load_all(repo: &Repo) -> Result<Vec<Spec>> {
    load_visible(repo, Visible(None))
}

/// Load the spec directories that hold a file of `files` (sorted, as
/// [`Repo::tracked_files`] gives them), reading only the files listed.
pub fn load_known(repo: &Repo, files: &[String]) -> Result<Vec<Spec>> {
    load_visible(repo, Visible(Some(files)))
}

fn load_visible(repo: &Repo, visible: Visible) -> Result<Vec<Spec>> {
    let mut specs = Vec::new();
    for name in repo.list_dir("specs")? {
        let Some(number) = number_of(&name) else {
            continue;
        };
        let dir = format!("specs/{name}");
        if repo.path(&dir).is_dir() && visible.dir(&dir) {
            specs.push(load(repo, visible, &name, number)?);
        }
    }
    Ok(specs)
}

fn load(repo: &Repo, visible: Visible, name: &str, number: u32) -> Result<Spec> {
    let path = format!("specs/{name}/spec.md");
    let text = visible.read(repo, &path)?;
    let header = match &text {
        Some(t) => header::parse(t),
        None => Err(HeaderError {
            line: 1,
            message: "spec.md is missing".to_owned(),
        }),
    };
    let parsed = parse_criteria(text.as_deref().unwrap_or(""));
    let plan_path = format!("specs/{name}/plan.md");
    let plan = visible.read(repo, &plan_path)?.map(|t| Plan {
        path: plan_path,
        header: header::parse(&t),
        rows: parse_rows(&t),
        files: parse_files_touched(&t),
    });
    Ok(Spec {
        number,
        path,
        header,
        criteria: parsed.criteria,
        malformed: parsed.malformed,
        criteria_heading: parsed.heading,
        plan,
    })
}

/// Result of scanning the criteria section.
#[derive(Debug, Default)]
pub struct ParsedCriteria {
    /// Well-formed items.
    pub criteria: Vec<Criterion>,
    /// Malformed items.
    pub malformed: Vec<(usize, String)>,
    /// Line of the section heading.
    pub heading: Option<usize>,
}

/// Parse `- **AC-n** — text` at the start of an item line. A bullet that
/// names a criterion but is indented or uses `*` / `+` is malformed, not ignored.
fn parse_item(line: &str) -> Option<std::result::Result<(u32, String), String>> {
    let marked = line.trim_start().strip_prefix(['-', '*', '+'])?;
    if !marked.trim_start().starts_with("**AC-") {
        return None;
    }
    let Some(rest) = line.strip_prefix("- **AC-") else {
        return Some(Err(FORMAT.to_owned()));
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = rest[digits.len()..].strip_prefix("**");
    let text = after
        .map(str::trim_start)
        .and_then(|a| a.strip_prefix('—').or_else(|| a.strip_prefix("- ")));
    Some(match (digits.parse::<u32>(), text) {
        (Ok(n), Some(t)) => Ok((n, t.trim().to_owned())),
        _ => Err(FORMAT.to_owned()),
    })
}

/// Message of a malformed criterion item.
const FORMAT: &str = "a criterion must be a top-level bullet reading `- **AC-n** — text`";

/// True when the line cannot continue a criterion item.
fn ends_item(line: &str) -> bool {
    let t = line.trim_start();
    t.is_empty() || t.starts_with("- ") || t.starts_with('#') || t.starts_with("<!--")
}

/// Line-by-line state of the criteria scan.
#[derive(Default)]
struct Scan {
    out: ParsedCriteria,
    in_section: bool,
    in_comment: bool,
    open: bool,
}

impl Scan {
    fn line(&mut self, number: usize, line: &str) {
        if self.in_comment || line.trim_start().starts_with("<!--") {
            self.in_comment = !line.contains("-->");
            self.open = false;
        } else if let Some(heading) = line.strip_prefix("## ") {
            self.in_section = heading.trim() == "Acceptance criteria";
            if self.in_section {
                self.out.heading = Some(number);
            }
            self.open = false;
        } else if self.in_section {
            self.section_line(number, line);
        }
    }

    fn section_line(&mut self, number: usize, line: &str) {
        match parse_item(line) {
            Some(Ok((n, text))) => {
                self.open = true;
                self.out.criteria.push(Criterion {
                    number: n,
                    line: number,
                    text,
                });
            }
            Some(Err(msg)) => {
                self.open = false;
                self.out.malformed.push((number, msg));
            }
            None if self.open && !ends_item(line) => {
                if let Some(last) = self.out.criteria.last_mut() {
                    last.text.push(' ');
                    last.text.push_str(line.trim());
                }
            }
            None => self.open = false,
        }
    }
}

/// Scan the `## Acceptance criteria` section of a spec.
pub fn parse_criteria(text: &str) -> ParsedCriteria {
    let mut scan = Scan::default();
    for (index, line) in text.lines().enumerate() {
        scan.line(index + 1, line);
    }
    scan.out
}

/// Split a Markdown table row into trimmed cells (`\|` and `|` inside
/// backticks do not split).
fn split_cells(row: &str) -> Vec<String> {
    let inner = row.trim().trim_start_matches('|').trim_end_matches('|');
    let (mut cells, mut cell) = (Vec::new(), String::new());
    let (mut in_code, mut escaped) = (false, false);
    for c in inner.chars() {
        if c == '|' && !in_code && !escaped {
            cells.push(cell.trim().to_owned());
            cell.clear();
        } else {
            in_code ^= c == '`';
            cell.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    cells.push(cell.trim().to_owned());
    cells
}

fn parse_ac(token: &str) -> Option<u32> {
    token.trim().strip_prefix("AC-")?.parse().ok()
}

/// Criteria named by a first cell: `AC-1`, `AC-1, AC-2`, `AC-1 to AC-3`.
fn parse_criterion_cell(cell: &str) -> Vec<u32> {
    let mut numbers = Vec::new();
    for part in cell.split(',') {
        if let Some((lo, hi)) = part.split_once(" to ") {
            if let (Some(lo), Some(hi)) = (parse_ac(lo), parse_ac(hi)) {
                numbers.extend(lo..=hi);
            }
        } else if let Some(n) = parse_ac(part) {
            numbers.push(n);
        }
    }
    numbers
}

/// Rows of the `## Verification` table whose first cell names criteria.
pub fn parse_rows(plan: &str) -> Vec<VerificationRow> {
    let mut rows = Vec::new();
    let mut in_section = false;
    for (index, line) in plan.lines().enumerate() {
        if let Some(heading) = line.strip_prefix("## ") {
            in_section = heading.trim() == "Verification";
        } else if in_section && line.trim_start().starts_with('|') {
            let cells = split_cells(line);
            let numbers = parse_criterion_cell(&cells[0]);
            if !numbers.is_empty() {
                rows.push(VerificationRow {
                    numbers,
                    line: index + 1,
                    verification: cells.get(2).cloned().unwrap_or_default(),
                });
            }
        }
    }
    rows
}

/// Backticked tokens of a cell; text outside backticks is ignored.
fn backticked(cell: &str) -> Vec<String> {
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Paths and patterns of the `## Files touched` table: every backticked token
/// of the first cell of a row.
pub fn parse_files_touched(plan: &str) -> Vec<ListedFile> {
    let mut files = Vec::new();
    let mut in_section = false;
    for (index, line) in plan.lines().enumerate() {
        if let Some(heading) = line.strip_prefix("## ") {
            in_section = heading.trim() == "Files touched";
        } else if in_section && line.trim_start().starts_with('|') {
            let cells = split_cells(line);
            files.extend(backticked(&cells[0]).into_iter().map(|pattern| ListedFile {
                pattern,
                line: index + 1,
            }));
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0002/AC-6
    #[test]
    fn criteria_wrap_over_lines_and_skip_comments() {
        let text = "## Acceptance criteria\n<!--\n- **AC-9** — ignored\n-->\n- **AC-1** — THE a SHALL\n  b.\n- **AC-2** - THE c SHALL d.\n\nprose\n## Next\n- **AC-3** — outside\n";
        let parsed = parse_criteria(text);
        let numbers: Vec<u32> = parsed.criteria.iter().map(|c| c.number).collect();
        assert_eq!(numbers, [1, 2]);
        assert_eq!(parsed.criteria[0].text, "THE a SHALL b.");
        assert_eq!(parsed.criteria[0].line, 5);
        assert_eq!(parsed.heading, Some(1));
    }

    // verifies: SPEC-0002/AC-6
    #[test]
    fn malformed_items_are_reported() {
        let parsed = parse_criteria("## Acceptance criteria\n- **AC-1** THE a SHALL b.\n");
        assert_eq!(parsed.malformed.len(), 1);
        assert_eq!(parsed.malformed[0].0, 2);
    }

    // verifies: SPEC-0002/AC-6
    #[test]
    fn indented_or_starred_criteria_are_malformed_not_ignored() {
        let text = "## Acceptance criteria\n* **AC-1** — THE a SHALL b.\n  - **AC-2** — THE a SHALL b.\n+ **AC-3** — x\n- **AC-4** — THE a SHALL b.\n- plain item\n";
        let parsed = parse_criteria(text);
        let lines: Vec<usize> = parsed.malformed.iter().map(|m| m.0).collect();
        assert_eq!(lines, [2, 3, 4]);
        assert_eq!(parsed.criteria.len(), 1);
    }

    // verifies: SPEC-0002/AC-1
    #[test]
    fn verification_cells_name_one_or_several_criteria() {
        let plan = "## Verification\n| Criterion | Kind | Verification |\n|---|---|---|\n| AC-1 | t | `a.rs::x` |\n| AC-2, AC-4 | t | b |\n| AC-5 to AC-7 | t | `c \\| d` |\n| other | t | x |\n## After\n| AC-9 | t | x |\n";
        let rows = parse_rows(plan);
        let all: Vec<Vec<u32>> = rows.iter().map(|r| r.numbers.clone()).collect();
        assert_eq!(all, [vec![1], vec![2, 4], vec![5, 6, 7]]);
        assert_eq!(rows[0].verification, "`a.rs::x`");
        assert_eq!(rows[2].verification, "`c \\| d`");
        assert_eq!(rows[1].line, 5);
    }

    // verifies: SPEC-0002/AC-8
    #[test]
    fn files_touched_keep_backticked_tokens_only() {
        let plan = "## Files touched\n| Path | Change | Notes |\n|---|---|---|\n| `a/{b,c}.rs`, `d/` and text | new | `ignored` |\n| plain | x | y |\n## After\n| `z` | x | y |\n";
        let files = parse_files_touched(plan);
        let listed: Vec<(&str, usize)> =
            files.iter().map(|f| (f.pattern.as_str(), f.line)).collect();
        assert_eq!(listed, [("a/{b,c}.rs", 4), ("d/", 4)]);
    }

    // verifies: SPEC-0002/AC-5
    #[test]
    fn spec_directory_names() {
        assert_eq!(number_of("0007-kailos-watch"), Some(7));
        assert_eq!(number_of("_template"), None);
        assert_eq!(number_of("007-x"), None);
    }
}
