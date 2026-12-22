//! Diff rules of `check --base <rev>`: behaviour drift (AC-8).

use crate::glob::Pattern;
use crate::report::{Finding, clean_short};
use crate::spec::Spec;

/// Files every change must touch or that tools generate: never reported as
/// drift. Anything under `specs/` is exempt too (a spec cannot drift from itself).
pub const EXEMPT_FILES: [&str; 4] = [
    "CHANGELOG.md",
    "Cargo.lock",
    "docs/traceability.md",
    "docs/process/metrics.md",
];

/// Directory whose files are never reported as drift.
const SPECS_DIR: &str = "specs/";

/// Rule name of drift findings.
pub const DRIFT_RULE: &str = "drift";

/// True for files that never count as drift.
fn is_exempt(path: &str) -> bool {
    path.starts_with(SPECS_DIR) || EXEMPT_FILES.contains(&path)
}

/// One spec with a `Files touched` table, ready to match files against.
struct Listing<'a> {
    spec: &'a Spec,
    /// Compiled patterns with the line of their table row.
    entries: Vec<(Pattern, usize)>,
    /// `spec.md` or `plan.md` is in the diff.
    changed: bool,
    /// The spec says `implemented`.
    implemented: bool,
}

impl Listing<'_> {
    /// Line of the first row that lists `path`.
    fn line_of(&self, path: &str) -> Option<usize> {
        self.entries
            .iter()
            .find(|(pattern, _)| pattern.matches(path))
            .map(|(_, line)| *line)
    }
}

/// The specs with a `Files touched` table. Whether a spec is `implemented` is
/// read from the working tree: when its `spec.md` is unchanged that is also
/// its status at the base, and when it changed the drift is cleared anyway.
fn listings<'a>(specs: &'a [Spec], changed: &[String]) -> Vec<Listing<'a>> {
    let mut out = Vec::new();
    for spec in specs {
        let Some(plan) = spec.plan.as_ref().filter(|p| !p.files.is_empty()) else {
            continue;
        };
        let touched = |p: &str| changed.iter().any(|c| c == p);
        out.push(Listing {
            spec,
            entries: plan
                .files
                .iter()
                .map(|f| (Pattern::new(&f.pattern), f.line))
                .collect(),
            changed: touched(&spec.path) || touched(&plan.path),
            implemented: spec.value("status") == Some("implemented"),
        });
    }
    out
}

/// Behaviour drift (AC-8): a changed file listed by an implemented spec,
/// while neither that spec nor another spec listing the file changed.
/// One finding per (spec, file), reported at the plan row that lists the file.
pub fn drift(changed: &[String], specs: &[Spec]) -> Vec<Finding> {
    let listings = listings(specs, changed);
    let mut findings = Vec::new();
    for file in changed.iter().filter(|f| !is_exempt(f)) {
        let owners: Vec<&Listing> = listings
            .iter()
            .filter(|l| l.line_of(file).is_some())
            .collect();
        if owners.iter().any(|l| l.changed) {
            continue;
        }
        for owner in owners.iter().filter(|l| l.implemented) {
            findings.push(finding(owner, file));
        }
    }
    findings
}

fn finding(owner: &Listing, file: &str) -> Finding {
    let id = format!("SPEC-{:04}", owner.spec.number);
    let plan_path = owner.spec.plan.as_ref().map_or("", |p| p.path.as_str());
    Finding::new(
        plan_path,
        owner.line_of(file).unwrap_or(1),
        DRIFT_RULE,
        format!(
            "`{}` changed but {id} (implemented) lists it and neither {id} nor another spec listing it changed: update the spec or its plan, or ask a maintainer for the `no-behaviour-change` label",
            clean_short(file, 120)
        ),
    )
}
