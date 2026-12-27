//! Locations of everything the lab stores, resolved from the environment.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::{LabError, Result};
use crate::seed;

/// Environment variable of the data root.
pub const DATA_ENV: &str = "KAILOS_LAB_DATA";
/// Environment variable of the output root.
pub const OUT_ENV: &str = "KAILOS_LAB_OUT";
/// Data root inside the container.
pub const DEFAULT_DATA: &str = "/data";
/// Output root inside the container.
pub const DEFAULT_OUT: &str = "/out";
/// Repository mount inside the container (read-only).
pub const REPO: &str = "/repo";

/// Roots of the lab layout; all other paths derive from them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    data: PathBuf,
    out: PathBuf,
}

impl Paths {
    /// Build from explicit roots.
    pub fn new(data: impl Into<PathBuf>, out: impl Into<PathBuf>) -> Self {
        Self {
            data: data.into(),
            out: out.into(),
        }
    }

    /// Build from `KAILOS_LAB_DATA` and `KAILOS_LAB_OUT`, with container defaults.
    pub fn from_env() -> Self {
        Self::from_values(std::env::var_os(DATA_ENV), std::env::var_os(OUT_ENV))
    }

    fn from_values(data: Option<OsString>, out: Option<OsString>) -> Self {
        let pick = |v: Option<OsString>, default: &str| match v {
            Some(v) if !v.is_empty() => PathBuf::from(v),
            _ => PathBuf::from(default),
        };
        Self {
            data: pick(data, DEFAULT_DATA),
            out: pick(out, DEFAULT_OUT),
        }
    }

    /// Data root.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// Output root.
    pub fn out(&self) -> &Path {
        &self.out
    }

    /// Lock file serialising limit checks.
    pub fn lock(&self) -> PathBuf {
        self.data.join("lock")
    }

    /// Lock file serialising image downloads and builds.
    pub fn image_lock(&self) -> PathBuf {
        self.data.join("image.lock")
    }

    /// Scratch directory of one image build, unique per process.
    pub fn build_dir(&self, pid: u32) -> PathBuf {
        self.data.join(format!("work-{pid}"))
    }

    /// Serial log of the last image build, kept in the output directory.
    pub fn image_build_log(&self) -> PathBuf {
        self.out.join("image-build/serial.log")
    }

    /// Host path (`out/lab/...`) of a file under the output root; any other
    /// path is shown as it is.
    pub fn host_path(&self, path: &Path) -> String {
        match path.strip_prefix(&self.out) {
            Ok(rel) => format!("out/lab/{}", rel.display()),
            Err(_) => path.display().to_string(),
        }
    }

    /// Directory of base images.
    pub fn base_dir(&self) -> PathBuf {
        self.data.join("images/base")
    }

    /// Base image of an archive date.
    pub fn base_image(&self, date: &str) -> PathBuf {
        self.base_dir().join(format!("{date}.qcow2"))
    }

    /// Directory of ready (provisioned) images.
    pub fn ready_dir(&self) -> PathBuf {
        self.data.join("images/ready")
    }

    /// Ready image of an archive date.
    pub fn ready_image(&self, date: &str) -> PathBuf {
        self.ready_image_version(date, seed::VERSION)
    }

    /// Ready image of `date` provisioned with `version`: `<date>-v<version>.qcow2`.
    /// The version is in the name so an image a VM is backed by is never
    /// rebuilt in place.
    pub fn ready_image_version(&self, date: &str, version: u32) -> PathBuf {
        self.ready_dir().join(format!("{date}-v{version}.qcow2"))
    }

    /// Directory holding all VMs.
    pub fn vms_dir(&self) -> PathBuf {
        self.data.join("vms")
    }

    /// Directory of one VM; the name is validated.
    pub fn vm_dir(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vms_dir().join(validate_name(name)?))
    }

    /// Disk of a VM.
    pub fn disk(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(name)?.join("disk.qcow2"))
    }

    /// UEFI variables of a VM.
    pub fn vars(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(name)?.join("vars.fd"))
    }

    /// QMP socket of a VM.
    pub fn qmp_sock(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(name)?.join("qmp.sock"))
    }

    /// Serial log of a VM (data volume copy).
    pub fn serial_log(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(name)?.join("serial.log"))
    }

    /// QEMU pid file of a VM.
    pub fn pid_file(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(name)?.join("qemu.pid"))
    }

    /// Metadata file of a VM.
    pub fn meta(&self, name: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(name)?.join("meta.json"))
    }

    /// Snapshot directory of a VM.
    pub fn snaps_dir(&self, vm: &str) -> Result<PathBuf> {
        Ok(self.vm_dir(vm)?.join("snaps"))
    }

    /// Snapshot overlay of a VM; both names are validated.
    pub fn snapshot(&self, vm: &str, snap: &str) -> Result<PathBuf> {
        Ok(self
            .snaps_dir(vm)?
            .join(format!("{}.qcow2", validate_name(snap)?)))
    }

    /// Output directory of a VM (host: `out/lab/<name>`).
    pub fn out_dir(&self, name: &str) -> Result<PathBuf> {
        Ok(self.out.join(validate_name(name)?))
    }

    /// Screenshot number `n` of a VM.
    pub fn screenshot(&self, name: &str, n: u32) -> Result<PathBuf> {
        Ok(self.out_dir(name)?.join(format!("shot-{n}.png")))
    }

    /// Serial log copied to the output directory.
    pub fn out_serial_log(&self, name: &str) -> Result<PathBuf> {
        Ok(self.out_dir(name)?.join("serial.log"))
    }
}

/// Check a VM or snapshot name against `[a-z0-9][a-z0-9-]{0,31}`.
pub fn validate_name(name: &str) -> Result<&str> {
    let mut bytes = name.bytes();
    let first_ok = bytes
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let rest_ok = bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if first_ok && rest_ok && name.len() <= 32 {
        Ok(name)
    } else {
        Err(LabError::Usage(format!(
            "invalid name `{name}`: use 1 to 32 characters of [a-z0-9-], starting with a letter or digit"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: internal — path layout and name validation
    #[test]
    fn names_follow_the_pattern() {
        for ok in ["a", "0", "dev-1", &"a".repeat(32)] {
            assert!(validate_name(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "-a",
            "A",
            "a_b",
            "a/b",
            "..",
            "a.b",
            "a b",
            &"a".repeat(33),
        ] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
    }

    // verifies: internal — path layout and name validation
    #[test]
    fn traversal_is_refused_everywhere() {
        let paths = Paths::new("/data", "/out");
        assert!(paths.vm_dir("../etc").is_err());
        assert!(paths.snapshot("vm", "../x").is_err());
        assert!(paths.screenshot("a/b", 1).is_err());
    }

    // verifies: internal — path layout and name validation
    #[test]
    fn layout_matches_the_contract() {
        let p = Paths::new("/data", "/out");
        assert_eq!(p.lock(), Path::new("/data/lock"));
        assert_eq!(
            p.base_image("2026-12-01"),
            Path::new("/data/images/base/2026-12-01.qcow2")
        );
        assert_eq!(
            p.ready_image("2026-12-01"),
            Path::new("/data/images/ready/2026-12-01-v3.qcow2")
        );
        assert_eq!(
            p.disk("vm1").unwrap(),
            Path::new("/data/vms/vm1/disk.qcow2")
        );
        assert_eq!(
            p.qmp_sock("vm1").unwrap(),
            Path::new("/data/vms/vm1/qmp.sock")
        );
        assert_eq!(
            p.snapshot("vm1", "s1").unwrap(),
            Path::new("/data/vms/vm1/snaps/s1.qcow2")
        );
        assert_eq!(
            p.screenshot("vm1", 2).unwrap(),
            Path::new("/out/vm1/shot-2.png")
        );
        assert_eq!(
            p.out_serial_log("vm1").unwrap(),
            Path::new("/out/vm1/serial.log")
        );
    }

    // verifies: internal — path layout of the image build
    #[test]
    fn build_artifacts_and_host_paths() {
        let p = Paths::new("/data", "/out");
        assert_eq!(p.image_lock(), Path::new("/data/image.lock"));
        assert_eq!(p.build_dir(7), Path::new("/data/work-7"));
        assert_eq!(
            p.host_path(&p.image_build_log()),
            "out/lab/image-build/serial.log"
        );
        assert_eq!(p.host_path(Path::new("/elsewhere/x")), "/elsewhere/x");
    }

    // verifies: internal — path layout and name validation
    #[test]
    fn roots_default_to_the_container_layout() {
        let p = Paths::from_values(None, Some(OsString::new()));
        assert_eq!(p, Paths::new("/data", "/out"));
        let p = Paths::from_values(Some("/x".into()), Some("/y".into()));
        assert_eq!((p.data(), p.out()), (Path::new("/x"), Path::new("/y")));
    }
}
