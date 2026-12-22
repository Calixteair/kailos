//! Spec rules: header (AC-5), EARS wording and numbering (AC-6),
//! verification rows (AC-1).

use std::collections::{BTreeMap, BTreeSet};

use crate::date;
use crate::ears;
use crate::header::{self, Entry, Header};
use crate::report::Finding;
use crate::spec::{Index, Spec};

/// Statuses a spec can have.
pub const STATUSES: [&str; 6] = [
    "draft",
    "clarified",
    "approved",
    "planned",
    "implemented",
    "superseded",
];

const SPEC_KEYS: [&str; 10] = [
    "id",
    "title",
    "status",
    "tier",
    "author",
    "created",
    "updated",
    "adrs",
    "supersedes",
    "superseded_by",
];

const PLAN_KEYS: [&str; 3] = ["spec", "status", "updated"];

/// Placeholder a fresh template carries for the author.
pub const AUTHOR_PLACEHOLDER: &str = "<github-handle>";

/// Run every spec rule on every spec.
pub fn check(specs: &[Spec], index: &Index) -> Vec<Finding> {
    let mut findings = duplicate_numbers(specs);
    for spec in specs {
        findings.extend(header_findings(spec, index));
        findings.extend(plan_header_findings(spec));
        findings.extend(criteria_findings(spec));
        findings.extend(verification_findings(spec));
    }
    findings
}

/// Two folders with the same number: one finding, at the later folder, naming both.
fn duplicate_numbers(specs: &[Spec]) -> Vec<Finding> {
    let mut first: BTreeMap<u32, &Spec> = BTreeMap::new();
    let mut findings = Vec::new();
    for spec in specs {
        match first.get(&spec.number) {
            Some(earlier) => findings.push(Finding::new(
                &spec.path,
                1,
                "header",
                format!(
                    "SPEC-{:04} is used by two folders, `{}` and `{}`: every spec has its own number",
                    spec.number,
                    earlier.dir(),
                    spec.dir()
                ),
            )),
            None => {
                first.insert(spec.number, spec);
            }
        }
    }
    findings
}

fn header_findings(spec: &Spec, index: &Index) -> Vec<Finding> {
    let header = match &spec.header {
        Ok(h) => h,
        Err(e) => return vec![Finding::new(&spec.path, e.line, "header", &e.message)],
    };
    let draft = header.value("status") == Some("draft");
    let mut problems = header::check_keys(header, &SPEC_KEYS);
    for entry in &header.entries {
        if let Some(msg) = validate_entry(entry, spec, index, draft) {
            problems.push((entry.line, msg));
        }
    }
    problems
        .into_iter()
        .map(|(line, msg)| Finding::new(&spec.path, line, "header", msg))
        .collect()
}

fn validate_entry(entry: &Entry, spec: &Spec, index: &Index, draft: bool) -> Option<String> {
    let value = entry.value.as_str();
    match entry.key.as_str() {
        "id" => (value != format!("SPEC-{:04}", spec.number))
            .then(|| format!("`id` must be SPEC-{:04} (the folder number)", spec.number)),
        "title" => value.is_empty().then(|| "`title` is empty".to_owned()),
        "status" => (!STATUSES.contains(&value))
            .then(|| format!("unknown status `{value}`; use {}", STATUSES.join(" | "))),
        "tier" => (value != "T2").then(|| "`tier` must be T2 (T0/T1 have no spec)".to_owned()),
        "author" => {
            let placeholder = draft && value == AUTHOR_PLACEHOLDER;
            (!placeholder && !header::is_handle(value))
                .then(|| "`author` must be a GitHub handle".to_owned())
        }
        "created" | "updated" => {
            (!date::is_valid(value)).then(|| format!("`{}` must be a YYYY-MM-DD date", entry.key))
        }
        "adrs" => check_refs(value, "ADR-", &index.adrs, "adrs"),
        "supersedes" | "superseded_by" => (value != "null"
            && header::parse_ref(value, "SPEC-").is_none_or(|n| !index.specs.contains(&n)))
        .then(|| format!("`{}` must be `null` or an existing SPEC-NNNN", entry.key)),
        _ => None,
    }
}

/// Check a `[PREFIX-NNNN, …]` list against the numbers that exist.
pub fn check_refs(
    value: &str,
    prefix: &str,
    existing: &BTreeSet<u32>,
    key: &str,
) -> Option<String> {
    let Some(items) = header::parse_list(value) else {
        return Some(format!(
            "`{key}` must be a list such as `[{prefix}0001]` or `[]`"
        ));
    };
    items
        .iter()
        .find_map(|item| match header::parse_ref(item, prefix) {
            Some(n) if existing.contains(&n) => None,
            _ => Some(format!("`{key}` names `{item}`, which does not exist")),
        })
}

fn plan_header_findings(spec: &Spec) -> Vec<Finding> {
    let Some(plan) = &spec.plan else {
        return Vec::new();
    };
    let header: &Header = match &plan.header {
        Ok(h) => h,
        Err(e) => return vec![Finding::new(&plan.path, e.line, "header", &e.message)],
    };
    let mut problems = header::check_keys(header, &PLAN_KEYS);
    for entry in &header.entries {
        let value = entry.value.as_str();
        let msg = match entry.key.as_str() {
            "spec" if value != format!("SPEC-{:04}", spec.number) => {
                Some(format!("`spec` must be SPEC-{:04}", spec.number))
            }
            "status" if !["draft", "approved"].contains(&value) => {
                Some("plan `status` must be draft or approved".to_owned())
            }
            "updated" if !date::is_valid(value) => {
                Some("`updated` must be a YYYY-MM-DD date".to_owned())
            }
            _ => None,
        };
        problems.extend(msg.map(|m| (entry.line, m)));
    }
    problems
        .into_iter()
        .map(|(line, msg)| Finding::new(&plan.path, line, "header", msg))
        .collect()
}

fn criteria_findings(spec: &Spec) -> Vec<Finding> {
    let mut findings: Vec<Finding> = spec
        .malformed
        .iter()
        .map(|(line, msg)| Finding::new(&spec.path, *line, "ears", msg))
        .collect();
    if spec.criteria.is_empty() && spec.malformed.is_empty() && spec.header.is_ok() {
        let line = spec.criteria_heading.unwrap_or(1);
        findings.push(Finding::new(
            &spec.path,
            line,
            "ears",
            "no acceptance criteria: add `- **AC-1** — …` under `## Acceptance criteria`",
        ));
    }
    findings.extend(numbering_findings(spec));
    findings.extend(spec.criteria.iter().filter_map(|c| {
        let err = ears::check(&c.text).err()?;
        let msg = format!("AC-{} is not valid EARS: {err}", c.number);
        Some(Finding::new(&spec.path, c.line, "ears", msg))
    }));
    findings
}

/// Duplicate and out-of-sequence criterion numbers.
fn numbering_findings(spec: &Spec) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    for (position, criterion) in spec.criteria.iter().enumerate() {
        let expected = u32::try_from(position + 1).unwrap_or(u32::MAX);
        let msg = if !seen.insert(criterion.number) {
            format!("duplicate criterion AC-{}", criterion.number)
        } else if criterion.number != expected {
            format!(
                "AC-{} is out of sequence: expected AC-{expected}",
                criterion.number
            )
        } else {
            continue;
        };
        findings.push(Finding::new(&spec.path, criterion.line, "ears", msg));
    }
    findings
}

fn verification_findings(spec: &Spec) -> Vec<Finding> {
    let status = spec.value("status");
    let Some(plan) = &spec.plan else {
        return missing_plan(spec, status);
    };
    let spec_name = format!("SPEC-{:04}", spec.number);
    let covered: BTreeSet<u32> = plan.rows.iter().flat_map(|r| r.numbers.clone()).collect();
    let mut findings: Vec<Finding> = spec
        .criteria
        .iter()
        .filter(|c| !covered.contains(&c.number))
        .map(|c| {
            let msg = format!(
                "{spec_name} AC-{} has no row in the Verification table of plan.md",
                c.number
            );
            Finding::new(&spec.path, c.line, "verification", msg)
        })
        .collect();
    if status != Some("draft") {
        findings.extend(unknown_rows(spec, &spec_name));
    }
    findings
}

/// A `planned` or `implemented` spec must have a plan.
fn missing_plan(spec: &Spec, status: Option<&str>) -> Vec<Finding> {
    if !matches!(status, Some("planned" | "implemented")) || spec.criteria.is_empty() {
        return Vec::new();
    }
    let msg = format!(
        "status `{}` requires a plan.md with a Verification table",
        status.unwrap_or("")
    );
    vec![Finding::new(
        spec.dir().to_owned() + "/plan.md",
        1,
        "verification",
        msg,
    )]
}

/// Rows naming a criterion the spec does not have.
fn unknown_rows(spec: &Spec, spec_name: &str) -> Vec<Finding> {
    let Some(plan) = &spec.plan else {
        return Vec::new();
    };
    let known: BTreeSet<u32> = spec.criteria.iter().map(|c| c.number).collect();
    let mut findings = Vec::new();
    for row in &plan.rows {
        for n in row.numbers.iter().filter(|n| !known.contains(n)) {
            let msg = format!("verification row for AC-{n}, which {spec_name} does not have");
            findings.push(Finding::new(&plan.path, row.line, "verification", msg));
        }
    }
    findings
}
