//! Lab configuration (`lab/lab.toml`).

use std::path::Path;

use serde::Deserialize;

use crate::error::{LabError, Result};

/// The whole configuration file; every key is optional.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LabConfig {
    /// Base image settings.
    pub image: ImageConfig,
    /// Resource limits.
    pub limits: Limits,
}

/// Base image settings.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ImageConfig {
    /// Age in days after which the base image is refreshed.
    pub max_age_days: u32,
    /// Pinned Arch archive date, `YYYY-MM-DD`.
    pub date: Option<String>,
}

/// Resource limits of the lab.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limits {
    /// Maximum number of VMs at once.
    pub max_vms: u32,
    /// Memory budget in MiB.
    pub memory_mb: u32,
    /// CPU budget.
    pub cpus: u32,
    /// Size budget of the whole data volume, in GiB.
    pub disk_gb: u32,
}

impl Default for ImageConfig {
    fn default() -> Self {
        Self {
            max_age_days: 7,
            date: None,
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_vms: 3,
            memory_mb: 4096,
            cpus: 4,
            disk_gb: 15,
        }
    }
}

impl LabConfig {
    /// Load a configuration file; a missing file gives the defaults.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(LabError::Env(format!(
                "cannot read {}: {err}",
                path.display()
            ))),
        }
    }

    /// Parse and validate a configuration text.
    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(text)
            .map_err(|err| LabError::Env(format!("invalid lab configuration: {err}")))?;
        if let Some(date) = &cfg.image.date {
            validate_date(date)?;
        }
        Ok(cfg)
    }
}

/// Check that `date` is a plausible `YYYY-MM-DD`.
fn validate_date(date: &str) -> Result<()> {
    let bad = || LabError::Env(format!("image.date must be YYYY-MM-DD, got `{date}`"));
    let parts: Vec<&str> = date.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return Err(bad());
    };
    let digits = |s: &str, len: usize| s.len() == len && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return Err(bad());
    }
    let month: u32 = month.parse().map_err(|_| bad())?;
    let day: u32 = day.parse().map_err(|_| bad())?;
    if (1..=12).contains(&month) && (1..=31).contains(&day) {
        Ok(())
    } else {
        Err(bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0005/AC-15, SPEC-0005/AC-17
    #[test]
    fn defaults_match_the_contract() {
        let cfg = LabConfig::default();
        assert_eq!(cfg.image.max_age_days, 7);
        assert_eq!(cfg.image.date, None);
        assert_eq!(
            cfg.limits,
            Limits {
                max_vms: 3,
                memory_mb: 4096,
                cpus: 4,
                disk_gb: 15
            }
        );
    }

    // verifies: internal — configuration parsing
    #[test]
    fn empty_text_gives_defaults() {
        assert_eq!(LabConfig::parse("").unwrap(), LabConfig::default());
    }

    // verifies: internal — configuration parsing
    #[test]
    fn partial_file_overrides_only_what_it_sets() {
        let cfg =
            LabConfig::parse("[limits]\nmax_vms = 1\n[image]\ndate = \"2026-12-01\"").unwrap();
        assert_eq!(cfg.limits.max_vms, 1);
        assert_eq!(cfg.limits.cpus, 4);
        assert_eq!(cfg.image.date.as_deref(), Some("2026-12-01"));
    }

    // verifies: internal — configuration parsing
    #[test]
    fn unknown_keys_are_refused() {
        assert!(LabConfig::parse("[limits]\nmax_vm = 1").is_err());
        assert!(LabConfig::parse("[other]\na = 1").is_err());
    }

    // verifies: internal — configuration parsing
    #[test]
    fn bad_dates_are_refused() {
        for date in [
            "2026-1-01",
            "20261201",
            "2026-13-01",
            "2026-12-32",
            "abcd-ef-gh",
            "2026-12-01x",
        ] {
            let text = format!("[image]\ndate = \"{date}\"");
            assert!(LabConfig::parse(&text).is_err(), "{date}");
        }
    }

    // verifies: internal — configuration parsing
    #[test]
    fn missing_file_gives_defaults() {
        let cfg = LabConfig::load(Path::new("/nonexistent/lab.toml")).unwrap();
        assert_eq!(cfg, LabConfig::default());
    }

    // verifies: internal — configuration parsing
    #[test]
    fn shipped_lab_toml_is_valid_and_equals_the_defaults() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lab/lab.toml");
        assert_eq!(LabConfig::load(&path).unwrap(), LabConfig::default());
    }
}
