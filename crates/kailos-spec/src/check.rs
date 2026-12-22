//! `check`: every repository rule in one pass; with `--base` also the diff
//! rules, with `--pr` also the pull request rules.

use std::path::PathBuf;

use crate::adr;
use crate::citations;
use crate::diff;
use crate::error::{Error, Result};
use crate::pr::{self, LabelState, Maintainers};
use crate::principles;
use crate::repo::Repo;
use crate::report::Finding;
use crate::spec::{self, Index, Spec};
use crate::spec_check;

/// What `check` was asked to do beyond the repository rules.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `--base <rev>`: compare the merge base of `<rev>` and `HEAD` with the working tree.
    pub base: Option<String>,
    /// `--pr <event.json>`: pull request rules (needs `base`).
    pub pr: Option<PathBuf>,
    /// `--strict`: drift findings count (CI); otherwise they are warnings.
    pub strict: bool,
}

/// Result of a run: findings decide the exit code, warnings and notes do not.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Rule violations, sorted.
    pub findings: Vec<Finding>,
    /// Drift reported without `--strict`.
    pub warnings: Vec<Finding>,
    /// One-line remarks (a label cleared the drift check).
    pub notes: Vec<String>,
}

/// Numbers of the specs and ADRs that exist.
fn index_of(specs: &[Spec], adrs: &[adr::Adr]) -> Index {
    Index {
        specs: specs.iter().map(|s| s.number).collect(),
        adrs: adrs.iter().map(|a| a.number).collect(),
    }
}

/// The repository rules (AC-1 to AC-7) and duplicate principle IDs.
fn repository_rules(repo: &Repo, specs: &[Spec]) -> Result<Vec<Finding>> {
    let adrs = adr::load_all(repo)?;
    let index = index_of(specs, &adrs);
    let tests = citations::scan(repo, &repo.files()?)?;
    let agents = principles::parse(&repo.read_opt(principles::AGENTS_PATH)?.unwrap_or_default());
    let mut findings = spec_check::check(specs, &index);
    findings.extend(adr::check(&adrs, specs, &index));
    findings.extend(citations::check(&tests, specs));
    findings.extend(principles::duplicates(&agents));
    findings.extend(principles::unnumbered(&agents));
    Ok(findings)
}

/// Maintainers at the base revision; the working tree file only when the base
/// has none (first introduction of the file), which is noted.
fn maintainers(repo: &Repo, base: &str, out: &mut Outcome) -> Result<Maintainers> {
    let text = match repo.show(base, pr::MAINTAINERS_PATH)? {
        Some(text) => text,
        None => {
            let own = repo.read_opt(pr::MAINTAINERS_PATH)?.ok_or_else(|| {
                Error::Usage(format!(
                    "{} exists neither at the base revision nor in the working tree: the pull request rules need it",
                    pr::MAINTAINERS_PATH
                ))
            })?;
            out.notes.push(format!(
                "{} does not exist at the base revision: the maintainers come from the pull request's own file (first introduction), which the pull request itself could edit",
                pr::MAINTAINERS_PATH
            ));
            own
        }
    };
    Ok(Maintainers::parse(&text))
}

/// The principle rules (AC-9) against the base revision.
fn principle_rules(repo: &Repo, base: &str) -> Result<Vec<Finding>> {
    let before = repo
        .show(base, principles::AGENTS_PATH)?
        .unwrap_or_default();
    let now = repo.read_opt(principles::AGENTS_PATH)?.unwrap_or_default();
    Ok(principles::compare(
        &principles::parse(&before),
        &principles::parse(&now),
    ))
}

/// What the diff rules compare: the base commit, the files changed since, the specs.
struct Range<'a> {
    base: &'a str,
    changed: &'a [String],
    specs: &'a [Spec],
}

/// Pull request rules; returns whether a maintainer set `no-behaviour-change`.
fn pull_request_rules(
    repo: &Repo,
    opts: &Options,
    range: &Range,
    out: &mut Outcome,
) -> Result<bool> {
    let Some(path) = &opts.pr else {
        return Ok(false);
    };
    let event = pr::load_event(path)?;
    let maintainers = maintainers(repo, range.base, out)?;
    out.findings.extend(pr::check(&pr::Context {
        event: &event,
        specs: range.specs,
        changed: range.changed,
        maintainers: &maintainers,
    }));
    Ok(pr::label_state(&event, pr::NO_CHANGE_LABEL, &maintainers) == LabelState::ByMaintainer)
}

/// Route drift: warnings, or findings unless a maintainer's label clears them.
fn route_drift(drift: Vec<Finding>, strict: bool, cleared: bool, out: &mut Outcome) {
    if !strict {
        out.warnings.extend(
            drift
                .into_iter()
                .map(|f| Finding::new(f.path, f.line, "warning", format!("drift: {}", f.message))),
        );
    } else if cleared {
        if !drift.is_empty() {
            out.notes.push(format!(
                "{} drift finding(s) cleared by the `{}` label set by a maintainer",
                drift.len(),
                pr::NO_CHANGE_LABEL
            ));
        }
    } else {
        out.findings.extend(drift);
    }
}

fn diff_rules(
    repo: &Repo,
    rev: &str,
    opts: &Options,
    specs: &[Spec],
    out: &mut Outcome,
) -> Result<()> {
    let base = repo.merge_base(rev)?;
    let changed = repo.changed_since(&base)?;
    out.findings.extend(principle_rules(repo, &base)?);
    let drift = diff::drift(&changed, specs);
    let cleared = pull_request_rules(
        repo,
        opts,
        &Range {
            base: &base,
            changed: &changed,
            specs,
        },
        out,
    )?;
    route_drift(drift, opts.strict, cleared, out);
    Ok(())
}

/// Run the rules; findings and warnings come back sorted.
pub fn run(repo: &Repo, opts: &Options) -> Result<Outcome> {
    let specs = spec::load_all(repo)?;
    let mut out = Outcome {
        findings: repository_rules(repo, &specs)?,
        ..Outcome::default()
    };
    if let Some(rev) = &opts.base {
        diff_rules(repo, rev, opts, &specs, &mut out)?;
    }
    for list in [&mut out.findings, &mut out.warnings] {
        list.sort();
        list.dedup();
    }
    Ok(out)
}
