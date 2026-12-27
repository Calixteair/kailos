//! The result every command returns, as one JSON object or short text.

use serde::Serialize;

use crate::error::LabError;

/// Who produced the exit code of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The lab itself.
    Lab,
    /// A command run inside the guest.
    Guest,
}

/// Outcome of one command. Paths in `data` are host paths under `out/lab/`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// Command name (`create`, `exec`, ...).
    pub command: String,
    /// Whether the command succeeded.
    pub ok: bool,
    /// Who produced `exit_code`.
    pub source: Source,
    /// Exit code of the command.
    pub exit_code: i32,
    /// Command-specific payload.
    pub data: serde_json::Value,
    /// Error message when `ok` is false.
    pub error: Option<String>,
}

impl Report {
    /// A successful report from the lab.
    pub fn success(command: &str, data: serde_json::Value) -> Self {
        Self {
            command: command.into(),
            ok: true,
            source: Source::Lab,
            exit_code: 0,
            data,
            error: None,
        }
    }

    /// A failed report built from a lab error.
    pub fn failure(command: &str, err: &LabError) -> Self {
        Self {
            command: command.into(),
            ok: false,
            source: Source::Lab,
            exit_code: i32::from(err.exit_code()),
            data: serde_json::Value::Null,
            error: Some(err.to_string()),
        }
    }

    /// Render for stdout: exactly one JSON object with `json`, else short text.
    pub fn render(&self, json: bool) -> String {
        if json {
            // A Report only holds JSON-compatible data, so this cannot fail.
            return serde_json::to_string(self).unwrap_or_else(|_| "{}".into());
        }
        match &self.error {
            Some(err) => format!("{}: error: {err}", self.command),
            None if self.data.is_null() => format!("{}: ok", self.command),
            None => format!("{}: ok\n{}", self.command, self.data),
        }
    }

    /// Print [`Report::render`] on stdout.
    pub fn print(&self, json: bool) {
        println!("{}", self.render(json));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0005/AC-18
    #[test]
    fn json_has_the_contract_keys() {
        let report = Report::success("list", serde_json::json!({"vms": []}));
        let value: serde_json::Value = serde_json::from_str(&report.render(true)).unwrap();
        assert_eq!(value["command"], "list");
        assert_eq!(value["ok"], true);
        assert_eq!(value["source"], "lab");
        assert_eq!(value["exit_code"], 0);
        assert_eq!(value["data"]["vms"], serde_json::json!([]));
        assert!(value["error"].is_null());
    }

    // verifies: internal — report format
    #[test]
    fn guest_source_is_lowercase() {
        let mut report = Report::success("exec", serde_json::Value::Null);
        report.source = Source::Guest;
        assert!(report.render(true).contains("\"source\":\"guest\""));
    }

    // verifies: SPEC-0005/AC-18
    #[test]
    fn failure_carries_code_and_message() {
        let report = Report::failure("start", &LabError::NotFound("vm x".into()));
        assert!(!report.ok);
        assert_eq!(report.exit_code, 127);
        assert_eq!(report.render(false), "start: error: not found: vm x");
        assert_eq!(report.render(true).lines().count(), 1);
    }
}
