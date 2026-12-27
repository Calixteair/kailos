//! KVM availability check, the first call of every command that creates something.

use std::fs::OpenOptions;
use std::path::Path;

use crate::error::{LabError, Result};

/// The KVM device node.
pub const DEVICE: &str = "/dev/kvm";

/// Fail with an actionable message when `/dev/kvm` is unusable.
pub fn check() -> Result<()> {
    check_device(Path::new(DEVICE))
}

/// Same as [`check`] for an explicit device path (tests use a temporary file).
/// The device must exist and open for reading and writing, as QEMU needs.
pub fn check_device(device: &Path) -> Result<()> {
    match OpenOptions::new().read(true).write(true).open(device) {
        Ok(_) => Ok(()),
        Err(err) => Err(LabError::Kvm(format!(
            "KVM is not usable ({}: {err}). To enable it: turn on virtualisation \
             (Intel VT-x or AMD-V) in the BIOS; load the `kvm_intel` or `kvm_amd` \
             module (`sudo modprobe kvm_intel`); give your user access to the device \
             (`sudo usermod -aG kvm $USER`, or an ACL: `sudo setfacl -m u:$USER:rw \
             /dev/kvm`); with the container, pass `--device /dev/kvm`.",
            device.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::testing::TempDir;

    // verifies: internal — device check helper
    #[test]
    fn usable_device_passes() {
        let dir = TempDir::new("kvm-ok");
        let device = dir.path().join("kvm");
        std::fs::write(&device, b"").unwrap();
        assert!(check_device(&device).is_ok());
    }

    // verifies: SPEC-0005/AC-13
    #[test]
    fn missing_device_explains_how_to_enable_kvm() {
        let dir = TempDir::new("kvm-missing");
        let err = check_device(&dir.path().join("kvm")).unwrap_err();
        let LabError::Kvm(msg) = err else {
            panic!("expected a Kvm error");
        };
        for hint in ["BIOS", "kvm_intel", "group", "--device /dev/kvm"] {
            assert!(
                msg.contains(hint) || hint == "group" && msg.contains("-aG kvm"),
                "{hint}"
            );
        }
    }
}
