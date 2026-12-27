//! Typed errors of the lab and their process exit codes.

use std::fmt;

/// Result alias used across the crate.
pub type Result<T> = std::result::Result<T, LabError>;

/// Every failure of a lab command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabError {
    /// A scenario step failed (`run`, `smoke`); exit code 1.
    StepFailed {
        /// Name of the failing step.
        step: String,
        /// What went wrong (names the full output log when one was saved).
        detail: String,
        /// Host path of the saved guest output of the failure, if any.
        log: Option<String>,
    },
    /// Lab or environment error; exit code 125.
    Env(String),
    /// KVM is unavailable; the message says how to enable it; exit code 125.
    Kvm(String),
    /// A resource limit would be exceeded; exit code 125.
    Limit {
        /// Name of the limit (`max_vms`, `memory_mb`, ...).
        name: String,
        /// What was requested against what is allowed.
        detail: String,
    },
    /// Usage error; exit code 126.
    Usage(String),
    /// Unknown VM, snapshot or scenario; exit code 127.
    NotFound(String),
}

impl LabError {
    /// Process exit code of this error.
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::StepFailed { .. } => 1,
            Self::Env(_) | Self::Kvm(_) | Self::Limit { .. } => 125,
            Self::Usage(_) => 126,
            Self::NotFound(_) => 127,
        }
    }
}

impl fmt::Display for LabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StepFailed { step, detail, .. } => write!(f, "step `{step}` failed: {detail}"),
            Self::Env(msg) | Self::Kvm(msg) | Self::Usage(msg) => f.write_str(msg),
            Self::Limit { name, detail } => write!(f, "limit `{name}` exceeded: {detail}"),
            Self::NotFound(what) => write!(f, "not found: {what}"),
        }
    }
}

impl std::error::Error for LabError {}

impl LabError {
    /// The error returned by the not-yet-written modules.
    pub fn not_implemented(function: &str) -> Self {
        Self::Env(format!("not implemented: {function}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: internal — error and exit code contract
    #[test]
    fn exit_codes_follow_the_contract() {
        let step = LabError::StepFailed {
            step: "s".into(),
            detail: "d".into(),
            log: None,
        };
        let limit = LabError::Limit {
            name: "max_vms".into(),
            detail: "4 > 3".into(),
        };
        assert_eq!(step.exit_code(), 1);
        assert_eq!(LabError::Env("e".into()).exit_code(), 125);
        assert_eq!(LabError::Kvm("k".into()).exit_code(), 125);
        assert_eq!(limit.exit_code(), 125);
        assert_eq!(LabError::Usage("u".into()).exit_code(), 126);
        assert_eq!(LabError::NotFound("n".into()).exit_code(), 127);
    }

    // verifies: internal — error and exit code contract
    #[test]
    fn display_names_the_limit_and_the_step() {
        let limit = LabError::Limit {
            name: "max_vms".into(),
            detail: "4 > 3".into(),
        };
        assert!(limit.to_string().contains("max_vms"));
        let step = LabError::StepFailed {
            step: "boot".into(),
            detail: "timeout".into(),
            log: None,
        };
        assert!(step.to_string().contains("boot"));
    }

    // verifies: internal — error and exit code contract
    #[test]
    fn not_implemented_is_an_env_error() {
        let err = LabError::not_implemented("vm::create");
        assert_eq!(err, LabError::Env("not implemented: vm::create".into()));
    }
}
