//! ADR rules (AC-7): header validation and orphan detection.

use crate::date;
use crate::error::Result;
use crate::header::{self, Entry, Header, HeaderError};
use crate::repo::Repo;
use crate::report::Finding;
use crate::spec::{self, Index, Spec};
use crate::spec_check::{self, AUTHOR_PLACEHOLDER};

const ADR_KEYS: [&str; 7] = [
    "id",
    "status",
    "date",
    "decision-makers",
    "specs",
    "scoping-migration",
    "supersedes",
];

const ADR_STATUSES: [&str; 4] = ["proposed", "accepted", "rejected", "deprecated"];

/// A file `docs/decisions/NNNN-title.md`.
#[derive(Debug)]
pub struct Adr {
    /// Number from the file name.
    pub number: u32,
    /// Repository-relative path.
    pub path: String,
    /// Whole file.
    pub text: String,
    /// Parsed header.
    pub header: std::result::Result<Header, HeaderError>,
}

/// Load every ADR (`_template.md` and other files are skipped).
pub fn load_all(repo: &Repo) -> Result<Vec<Adr>> {
    let mut adrs = Vec::new();
    for name in repo.list_dir("docs/decisions")? {
        let Some(stem) = name.strip_suffix(".md") else {
            continue;
        };
        let Some(number) = spec::number_of(stem) else {
            continue;
        };
        let path = format!("docs/decisions/{name}");
        let text = repo.read(&path)?;
        adrs.push(Adr {
            number,
            header: header::parse(&text),
            path,
            text,
        });
    }
    Ok(adrs)
}

/// Run the ADR rules.
pub fn check(adrs: &[Adr], specs: &[Spec], index: &Index) -> Vec<Finding> {
    let mut findings = Vec::new();
    for adr in adrs {
        findings.extend(header_findings(adr, index));
        if is_orphan(adr, adrs, specs) {
            findings.push(Finding::new(
                &adr.path,
                1,
                "adr-orphan",
                format!(
                    "ADR-{:04} is referenced by no spec and no other ADR: list it in a spec's `adrs`, or mark it `scoping-migration: true`",
                    adr.number
                ),
            ));
        }
    }
    findings
}

fn header_findings(adr: &Adr, index: &Index) -> Vec<Finding> {
    let header = match &adr.header {
        Ok(h) => h,
        Err(e) => return vec![Finding::new(&adr.path, e.line, "adr-header", &e.message)],
    };
    let proposed = header.value("status") == Some("proposed");
    let mut problems = header::check_keys(header, &ADR_KEYS);
    for entry in &header.entries {
        if let Some(msg) = validate_entry(entry, adr, index, proposed) {
            problems.push((entry.line, msg));
        }
    }
    problems
        .into_iter()
        .map(|(line, msg)| Finding::new(&adr.path, line, "adr-header", msg))
        .collect()
}

fn validate_entry(entry: &Entry, adr: &Adr, index: &Index, proposed: bool) -> Option<String> {
    let value = entry.value.as_str();
    match entry.key.as_str() {
        "id" => (value != format!("ADR-{:04}", adr.number))
            .then(|| format!("`id` must be ADR-{:04} (the file number)", adr.number)),
        "status" => check_status(value, index),
        "date" => (!date::is_valid(value)).then(|| "`date` must be a YYYY-MM-DD date".to_owned()),
        "decision-makers" => {
            let placeholder = proposed && value == AUTHOR_PLACEHOLDER;
            let handles =
                !value.is_empty() && value.split(',').all(|h| header::is_handle(h.trim()));
            (!placeholder && !handles)
                .then(|| "`decision-makers` must be GitHub handles".to_owned())
        }
        "specs" => spec_check::check_refs(value, "SPEC-", &index.specs, "specs"),
        "scoping-migration" => (!["true", "false"].contains(&value))
            .then(|| "`scoping-migration` must be true or false".to_owned()),
        "supersedes" => (value != "null"
            && header::parse_ref(value, "ADR-").is_none_or(|n| !index.adrs.contains(&n)))
        .then(|| "`supersedes` must be `null` or an existing ADR-NNNN".to_owned()),
        _ => None,
    }
}

fn check_status(value: &str, index: &Index) -> Option<String> {
    if ADR_STATUSES.contains(&value) {
        return None;
    }
    let target = value
        .strip_prefix("superseded by ")
        .and_then(|r| header::parse_ref(r, "ADR-"));
    match target {
        Some(n) if index.adrs.contains(&n) => None,
        Some(_) => Some("`status` names an ADR that does not exist".to_owned()),
        None => Some(format!(
            "unknown status `{value}`; use proposed | accepted | rejected | deprecated | superseded by ADR-NNNN"
        )),
    }
}

/// True when `text` mentions `ADR-NNNN` (not as the prefix of a longer number).
fn mentions(text: &str, number: u32) -> bool {
    let needle = format!("ADR-{number:04}");
    text.match_indices(&needle).any(|(at, _)| {
        !text[at + needle.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
    })
}

fn is_orphan(adr: &Adr, adrs: &[Adr], specs: &[Spec]) -> bool {
    let scoping = adr
        .header
        .as_ref()
        .is_ok_and(|h| h.value("scoping-migration") == Some("true"));
    let by_spec = specs.iter().any(|s| s.adr_refs().contains(&adr.number));
    let by_adr = adrs
        .iter()
        .filter(|other| other.number != adr.number)
        .any(|other| mentions(&other.text, adr.number));
    !(scoping || by_spec || by_adr)
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0002/AC-7
    #[test]
    fn mentions_ignores_longer_numbers() {
        assert!(mentions("see ADR-0003.", 3));
        assert!(mentions("ADR-0003", 3));
        assert!(!mentions("ADR-00031", 3));
        assert!(!mentions("ADR-0004", 3));
    }
}
