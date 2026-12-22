//! Pull request rules of `check --pr <event.json>` (AC-15, AC-16).
//!
//! Findings of the pull request itself have no file: they are reported as
//! `pull request:0: <rule>: <message>`. The body and the labels come from
//! GitHub and are untrusted: the body is never printed, every echoed value is
//! cleaned of control characters and shortened.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::date;
use crate::error::{Error, Result};
use crate::markdown::strip_comments;
use crate::report::{Finding, clean_short};
use crate::spec::Spec;

/// Path shown for findings that concern the pull request, not a file.
const PR_PATH: &str = "pull request";

/// Directories whose changes need a `Spec:` value.
const CODE_DIRS: [&str; 4] = ["core/", "modules/", "installer/", "crates/"];

/// Label that marks a T2 spec as approved.
pub const APPROVED_LABEL: &str = "spec-approved";

/// Label that clears the drift check.
pub const NO_CHANGE_LABEL: &str = "no-behaviour-change";

/// Path of the maintainers file.
pub const MAINTAINERS_PATH: &str = ".github/MAINTAINERS";

/// One label added or removed, as written by `pr-gates.yml`.
#[derive(Debug, Deserialize)]
pub struct LabelEvent {
    /// `labeled` or `unlabeled`.
    pub event: String,
    /// Label name.
    pub label: String,
    /// Handle of whoever did it (`null` for a deleted account).
    pub actor: Option<String>,
    /// RFC 3339 UTC timestamp.
    pub created_at: String,
}

/// The pull request data file.
#[derive(Debug, Deserialize)]
pub struct Event {
    /// Pull request body; `null` when empty.
    #[serde(default)]
    pub body: Option<String>,
    /// Labels currently set.
    #[serde(default)]
    pub labels: Vec<String>,
    /// Label history.
    #[serde(default)]
    pub label_events: Vec<LabelEvent>,
}

/// Read and validate `event.json`.
pub fn load_event(path: &Path) -> Result<Event> {
    let name = path.display().to_string();
    let text = fs::read_to_string(path).map_err(|e| Error::io(&name, e))?;
    let event: Event = serde_json::from_str(&text)
        .map_err(|e| Error::Data(format!("{}: {e}", clean_short(&name, 120))))?;
    for (i, ev) in event.label_events.iter().enumerate() {
        if date::parse_rfc3339(&ev.created_at).is_none() {
            return Err(Error::Data(format!(
                "{}: label_events[{i}].created_at is not an RFC 3339 UTC timestamp",
                clean_short(&name, 120)
            )));
        }
        if ev.event != "labeled" && ev.event != "unlabeled" {
            return Err(Error::Data(format!(
                "{}: label_events[{i}].event must be `labeled` or `unlabeled`",
                clean_short(&name, 120)
            )));
        }
    }
    Ok(event)
}

/// Handles allowed to set the gate labels (compared case-insensitively).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Maintainers(Vec<String>);

impl Maintainers {
    /// Parse the file: one handle per line, `#` starts a comment.
    pub fn parse(text: &str) -> Self {
        let handles = text
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .map(|l| l.trim_start_matches('@').to_lowercase())
            .filter(|l| !l.is_empty())
            .collect();
        Self(handles)
    }

    /// True when `handle` is listed.
    pub fn contains(&self, handle: &str) -> bool {
        let wanted = handle.to_lowercase();
        self.0.contains(&wanted)
    }
}

/// Who set a label, judged against the maintainers.
#[derive(Debug, PartialEq, Eq)]
pub enum LabelState {
    /// The label is not on the pull request.
    Missing,
    /// The latest `labeled` event comes from a maintainer.
    ByMaintainer,
    /// The latest `labeled` event comes from this handle, or from nobody known.
    ByOther(Option<String>),
}

/// State of `label`: the label must be set now, and its latest `labeled` event
/// (by time, later entries winning ties) must come from a maintainer.
pub fn label_state(event: &Event, label: &str, maintainers: &Maintainers) -> LabelState {
    if !event.labels.iter().any(|l| l == label) {
        return LabelState::Missing;
    }
    let latest = event
        .label_events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.event == "labeled" && e.label == label)
        .max_by_key(|(i, e)| (date::parse_rfc3339(&e.created_at), *i))
        .map(|(_, e)| e.actor.clone());
    match latest {
        Some(Some(actor)) if maintainers.contains(&actor) => LabelState::ByMaintainer,
        Some(actor) => LabelState::ByOther(actor),
        None => LabelState::ByOther(None),
    }
}

/// A value of the `Spec:` line.
#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    /// `T0`.
    T0,
    /// `T1`.
    T1,
    /// `SPEC-NNNN`.
    Spec(u32),
    /// Anything else, kept (cleaned) for the message.
    Other(String),
}

/// The `Spec:` line of a body.
#[derive(Debug, PartialEq, Eq)]
pub enum Field {
    /// No `Spec:` line.
    Absent,
    /// A `Spec:` line with no value, or the template placeholder.
    Empty,
    /// The values named.
    Values(Vec<Value>),
}

/// Lines of the body that are neither inside an HTML comment nor a code
/// fence, with the comments removed. CRLF is handled by `str::lines`.
fn visible_lines(body: &str) -> Vec<String> {
    let (mut in_comment, mut in_fence) = (false, false);
    let mut out = Vec::new();
    for line in body.lines() {
        let visible = strip_comments(line, &mut in_comment);
        let start = visible.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            in_fence = !in_fence;
        } else if !in_fence {
            out.push(visible);
        }
    }
    out
}

fn parse_value(token: &str) -> Value {
    match token {
        "T0" => Value::T0,
        "T1" => Value::T1,
        _ => token
            .strip_prefix("SPEC-")
            .filter(|d| d.len() == 4 && d.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|d| d.parse().ok())
            .map_or_else(|| Value::Other(clean_short(token, 40)), Value::Spec),
    }
}

/// Separators that start free text after the values: ` — `, ` – `, ` - `, `(`.
const NOTE_MARKERS: [&str; 4] = [" — ", " – ", " - ", "("];

/// The text after the key of a `Spec:` line, whatever its Markdown dressing:
/// a leading `- ` or `* `, `**Spec:**` or `**Spec**:`, any letter case.
fn after_spec_key(line: &str) -> Option<&str> {
    let text = line.trim_start();
    let text = text
        .strip_prefix("- ")
        .or_else(|| text.strip_prefix("* "))
        .unwrap_or(text)
        .trim_start();
    let bold = text.starts_with("**");
    let text = text.strip_prefix("**").unwrap_or(text);
    if !text.get(..4)?.eq_ignore_ascii_case("spec") {
        return None;
    }
    let mut rest = &text[4..];
    if bold {
        rest = rest.strip_prefix("**").unwrap_or(rest);
    }
    rest = rest.strip_prefix(':')?;
    Some(if bold {
        rest.strip_prefix("**").unwrap_or(rest)
    } else {
        rest
    })
}

/// The values of a `Spec:` line: free text after a separator is ignored, a
/// trailing `.` is dropped from each value.
fn line_values(rest: &str) -> Vec<Value> {
    let end = NOTE_MARKERS
        .iter()
        .filter_map(|m| rest.find(m))
        .min()
        .unwrap_or(rest.len());
    rest[..end]
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|t| t.trim_end_matches('.'))
        .filter(|t| !t.is_empty() && *t != "SPEC-NNNN")
        .map(parse_value)
        .collect()
}

/// Find the `Spec:` line of a body and split its values.
pub fn spec_field(body: Option<&str>) -> Field {
    let lines = visible_lines(body.unwrap_or(""));
    let Some(rest) = lines.iter().find_map(|l| after_spec_key(l)) else {
        return Field::Absent;
    };
    let values = line_values(rest);
    if values.is_empty() {
        Field::Empty
    } else {
        Field::Values(values)
    }
}

/// Everything the pull request rules look at.
pub struct Context<'a> {
    /// The event data.
    pub event: &'a Event,
    /// Specs of the working tree.
    pub specs: &'a [Spec],
    /// Files changed since the merge base.
    pub changed: &'a [String],
    /// Maintainers at the base revision.
    pub maintainers: &'a Maintainers,
}

fn pr_finding(rule: &'static str, message: impl Into<String>) -> Finding {
    Finding::new(PR_PATH, 0, rule, message)
}

const ACCEPTED: &str = "accepted values: SPEC-NNNN of an existing spec, T0 or T1";

/// AC-15: a `Spec:` value for every change to code, and only real values.
fn spec_field_findings(ctx: &Context, field: &Field) -> Vec<Finding> {
    match field {
        Field::Values(values) => value_findings(ctx, values),
        Field::Absent | Field::Empty => {
            let code = ctx
                .changed
                .iter()
                .filter(|f| CODE_DIRS.iter().any(|d| f.starts_with(d)))
                .count();
            if code == 0 {
                return Vec::new();
            }
            let state = if *field == Field::Absent {
                "no `Spec:` line"
            } else {
                "an empty `Spec:` line (template placeholder?)"
            };
            vec![pr_finding(
                "spec-field",
                format!(
                    "{code} file(s) under core/, modules/, installer/ or crates/ changed and the body has {state}; {ACCEPTED}"
                ),
            )]
        }
    }
}

/// One finding for all the unknown words, one per spec that does not exist.
fn value_findings(ctx: &Context, values: &[Value]) -> Vec<Finding> {
    let words: Vec<String> = values
        .iter()
        .filter_map(|v| match v {
            Value::Other(text) => Some(format!("`{text}`")),
            _ => None,
        })
        .collect();
    let mut findings = Vec::new();
    if !words.is_empty() {
        findings.push(pr_finding(
            "spec-field",
            format!(
                "`Spec:` value {} is not valid; {ACCEPTED}",
                words.join(", ")
            ),
        ));
    }
    for value in values {
        if let Value::Spec(n) = value
            && !ctx.specs.iter().any(|s| s.number == *n)
        {
            findings.push(pr_finding(
                "spec-field",
                format!("`Spec:` names SPEC-{n:04}, which does not exist; {ACCEPTED}"),
            ));
        }
    }
    findings
}

/// Existing specs named by the field, whose tier is not `T0` / `T1`.
fn t2_specs<'a>(ctx: &'a Context, field: &Field) -> Vec<&'a Spec> {
    let Field::Values(values) = field else {
        return Vec::new();
    };
    values
        .iter()
        .filter_map(|v| match v {
            Value::Spec(n) => ctx.specs.iter().find(|s| s.number == *n),
            _ => None,
        })
        .filter(|s| !matches!(s.value("tier"), Some("T0" | "T1")))
        .collect()
}

/// AC-16: a named T2 spec needs `spec-approved`, set by a maintainer.
fn approval_findings(ctx: &Context, field: &Field) -> Vec<Finding> {
    let named = t2_specs(ctx, field);
    if named.is_empty() {
        return Vec::new();
    }
    let ids: Vec<String> = named
        .iter()
        .map(|s| format!("SPEC-{:04}", s.number))
        .collect();
    let ids = ids.join(", ");
    let message = match label_state(ctx.event, APPROVED_LABEL, ctx.maintainers) {
        LabelState::ByMaintainer => return Vec::new(),
        LabelState::Missing => format!(
            "label `{APPROVED_LABEL}` is missing: {ids} is a T2 spec and needs it, set by a maintainer"
        ),
        LabelState::ByOther(actor) => format!(
            "label `{APPROVED_LABEL}` was set by {}, who is not a maintainer in {MAINTAINERS_PATH} at the base revision: a maintainer must set it for {ids}",
            actor.map_or_else(
                || "an unknown actor".to_owned(),
                |a| format!("`{}`", clean_short(&a, 40))
            )
        ),
    };
    vec![pr_finding("approval", message)]
}

/// The pull request rules: `Spec:` field (AC-15) and approval (AC-16).
pub fn check(ctx: &Context) -> Vec<Finding> {
    let field = spec_field(ctx.event.body.as_deref());
    let mut findings = spec_field_findings(ctx, &field);
    findings.extend(approval_findings(ctx, &field));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(body: &str) -> Field {
        spec_field(Some(body))
    }

    // verifies: SPEC-0002/AC-15
    #[test]
    fn spec_line_variants() {
        assert_eq!(
            values("Spec: T0\r\n\r\n## What"),
            Field::Values(vec![Value::T0])
        );
        assert_eq!(
            values("intro\nSpec: SPEC-0002, SPEC-0003 (gate 2: plans)\n"),
            Field::Values(vec![Value::Spec(2), Value::Spec(3)])
        );
        assert_eq!(values("Spec: <!-- SPEC-NNNN, T0 / T1 -->\n"), Field::Empty);
        assert_eq!(
            values("```\nSpec: T1\n```\n<!--\nSpec: T0\n-->\n"),
            Field::Absent
        );
        assert_eq!(spec_field(None), Field::Absent);
        assert_eq!(
            values("Spec: nope"),
            Field::Values(vec![Value::Other("nope".to_owned())])
        );
    }

    // verifies: SPEC-0002/AC-16
    #[test]
    fn maintainers_are_case_insensitive() {
        let m = Maintainers::parse("# c\n  Alice  # trailing\n@Bob\n");
        assert!(m.contains("ALICE") && m.contains("bob") && !m.contains("carol"));
    }
}
