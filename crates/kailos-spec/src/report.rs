//! The finding type shared by every rule family, and its output format.

use std::fmt;

/// One violation of a repository rule.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// Path relative to the repository root, `/` separated.
    pub path: String,
    /// 1-based line.
    pub line: usize,
    /// Short rule identifier, e.g. `ears`.
    pub rule: &'static str,
    /// Actionable message.
    pub message: String,
}

impl Finding {
    /// Build a finding.
    pub fn new(
        path: impl Into<String>,
        line: usize,
        rule: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            line,
            rule,
            message: message.into(),
        }
    }
}

/// Replace control characters (newlines, escapes) by spaces, so that text
/// from an untrusted source can never start a new output line or inject a
/// GitHub Actions workflow command.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// [`clean`], cut to `max` characters with an ellipsis.
pub fn clean_short(text: &str, max: usize) -> String {
    let cleaned = clean(text);
    if cleaned.chars().count() <= max {
        return cleaned;
    }
    let cut: String = cleaned.chars().take(max).collect();
    format!("{cut}…")
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            clean(&self.path),
            self.line,
            self.rule,
            clean(&self.message)
        )
    }
}

/// One-line summary printed after the findings; `warnings` are listed but
/// never change the verdict.
pub fn summary(findings: &[Finding], warnings: usize) -> String {
    let verdict = match findings.len() {
        0 => "check passed".to_owned(),
        1 => "1 finding".to_owned(),
        n => format!("{n} findings"),
    };
    match warnings {
        0 => format!("kailos-spec: {verdict}"),
        1 => format!("kailos-spec: {verdict}, 1 warning"),
        n => format!("kailos-spec: {verdict}, {n} warnings"),
    }
}
