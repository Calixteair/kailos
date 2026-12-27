//! cloud-init seed: a `cidata` ISO with `meta-data` and `user-data`.
//!
//! Only public material goes in a seed (an SSH public key, package names, a
//! mirror URL); it is stored on the data volume and read by the guest.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{LabError, Result};
use crate::exec::{Runner, SystemRunner};

/// Name of the seed ISO inside its directory.
pub const SEED_ISO: &str = "seed.iso";
/// Where the provisioning script lands in the guest.
const SCRIPT_PATH: &str = "/usr/local/bin/kailos-lab-provision.sh";
/// Marker file telling the guest it is a lab VM (read by the package test guard).
pub const VM_MARKER_PATH: &str = "/etc/kailos-lab-vm";
/// Content of [`VM_MARKER_PATH`].
pub const VM_MARKER: &str = "kailos-lab";
/// Version of the ready image provisioning. Bump it whenever the provisioning
/// changes something tests rely on: ready images built with another version
/// are rebuilt (and the old ones pruned once no VM uses them).
pub const VERSION: u32 = 3;
/// Line the script prints on the serial console when it went through.
pub const READY_MARKER: &str = "KAILOS-LAB-READY";

/// Provisioning of the *ready* image, run once in the guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provision {
    /// Pinned pacman mirror (Arch archive of a date); `None` keeps the image's mirrors.
    pub mirror: Option<String>,
    /// Packages installed next to the full system upgrade.
    pub packages: Vec<String>,
}

/// What a seed asks the guest to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedSpec {
    /// Public key of the `lab` user (one line).
    pub ssh_pubkey: String,
    /// Provisioning run at first boot, followed by a power off; `None` only creates the user.
    pub provision: Option<Provision>,
}

/// Write the plain seed of a VM (user `lab` with `ssh_pubkey`) in `dir` and
/// return the ISO path.
pub fn cidata(dir: &Path, ssh_pubkey: &str) -> Result<PathBuf> {
    let spec = SeedSpec {
        ssh_pubkey: ssh_pubkey.to_string(),
        provision: None,
    };
    build(dir, &spec, &SystemRunner)
}

/// Write `meta-data` and `user-data` for `spec` in `dir` and build the
/// `cidata` ISO with `xorriso`.
pub fn build(dir: &Path, spec: &SeedSpec, runner: &dyn Runner) -> Result<PathBuf> {
    let user_data = user_data(spec)?;
    let src = dir.join("cidata");
    fs::create_dir_all(&src)
        .map_err(|err| LabError::Env(format!("cannot create {}: {err}", src.display())))?;
    write(&src.join("meta-data"), META_DATA)?;
    write(&src.join("user-data"), &user_data)?;
    let iso = dir.join(SEED_ISO);
    let args: Vec<String> = [
        "-as",
        "mkisofs",
        "-V",
        "cidata",
        "-J",
        "-r",
        "-o",
        &iso.to_string_lossy(),
        &src.to_string_lossy(),
    ]
    .map(String::from)
    .to_vec();
    let out = runner.run("xorriso", &args)?;
    if out.status.success() {
        Ok(iso)
    } else {
        Err(LabError::Env(format!(
            "xorriso failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

const META_DATA: &str = "instance-id: kailos-lab\nlocal-hostname: lab\n";

/// The cloud-config of a seed. Values are emitted as JSON strings, which are
/// valid YAML, so nothing in them can break out of its scalar.
pub fn user_data(spec: &SeedSpec) -> Result<String> {
    check_pubkey(&spec.ssh_pubkey)?;
    let key = quote(&spec.ssh_pubkey);
    let mut text = String::from("#cloud-config\n");
    let Some(provision) = &spec.provision else {
        text.push_str(&format!(
            "users:\n  - name: lab\n    groups: [wheel]\n    shell: /bin/bash\n    \
             sudo: \"ALL=(ALL) NOPASSWD:ALL\"\n    lock_passwd: true\n    \
             ssh_authorized_keys: [{key}]\n"
        ));
        return Ok(text);
    };
    let script = provision_script(provision, &spec.ssh_pubkey)?;
    text.push_str(&format!(
        "write_files:\n  - path: {SCRIPT_PATH}\n    permissions: \"0755\"\n    content: {}\n",
        quote(&script)
    ));
    text.push_str(&format!("runcmd:\n  - [{}]\n", quote(SCRIPT_PATH)));
    text.push_str("power_state:\n  mode: poweroff\n  message: kailos-lab ready image built\n");
    text.push_str("  timeout: 30\n  condition: true\n");
    Ok(text)
}

/// Shell script run once in the guest to make the *ready* image.
fn provision_script(provision: &Provision, ssh_pubkey: &str) -> Result<String> {
    for package in &provision.packages {
        check_package(package)?;
    }
    let mut sh = String::from("#!/bin/sh\nset -eu\n");
    let upgrade = match &provision.mirror {
        Some(url) => {
            check_mirror(url)?;
            sh.push_str(&format!(
                "printf 'Server = %s\\n' {} > /etc/pacman.d/mirrorlist\n",
                shell_quote(url)
            ));
            "-Syyuu"
        }
        None => "-Syu",
    };
    sh.push_str("pacman-key --init\npacman-key --populate archlinux\n");
    sh.push_str(&format!(
        "pacman {upgrade} --noconfirm --needed {}\n",
        provision.packages.join(" ")
    ));
    sh.push_str(&format!(
        "id lab >/dev/null 2>&1 || useradd -m -G wheel -s /bin/bash lab\n\
         install -d -m 700 -o lab -g lab ~lab/.ssh\n\
         printf '%s\\n' {} > ~lab/.ssh/authorized_keys\n\
         chown lab:lab ~lab/.ssh/authorized_keys\n\
         chmod 600 ~lab/.ssh/authorized_keys\n\
         echo 'lab ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/lab\n\
         chmod 440 /etc/sudoers.d/lab\n\
         systemctl enable sshd.service\n",
        shell_quote(ssh_pubkey)
    ));
    sh.push_str(&format!(
        "systemctl disable cloud-init-local.service cloud-init-main.service \
         cloud-init-network.service cloud-config.service cloud-final.service || true\n\
         systemctl mask systemd-time-wait-sync.service\n\
         touch /etc/cloud/cloud-init.disabled\n\
         echo {VM_MARKER} > {VM_MARKER_PATH}\n\
         chown root:root {VM_MARKER_PATH}\n\
         chmod 0644 {VM_MARKER_PATH}\n\
         echo {READY_MARKER} > /dev/ttyS0\n"
    ));
    Ok(sh)
}

/// The packages the *ready* image carries for the lab.
pub fn guest_packages() -> Vec<String> {
    ["openssh", "sudo", "qemu-guest-agent"]
        .map(String::from)
        .to_vec()
}

/// Archive mirror line of a `YYYY-MM-DD` date (Arch Linux Archive).
pub fn archive_mirror(date: &str) -> Result<String> {
    let parts: Vec<&str> = date.split('-').collect();
    let ok = matches!(parts.as_slice(), [y, m, d]
        if y.len() == 4 && m.len() == 2 && d.len() == 2
            && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())));
    if !ok {
        return Err(LabError::Env(format!(
            "image date must be YYYY-MM-DD, got `{date}`"
        )));
    }
    Ok(format!(
        "https://archive.archlinux.org/repos/{}/{}/{}/$repo/os/$arch",
        parts[0], parts[1], parts[2]
    ))
}

fn check_pubkey(key: &str) -> Result<()> {
    let one_line = !key.is_empty() && !key.contains(['\n', '\r']);
    let known = ["ssh-ed25519 ", "ssh-rsa ", "ecdsa-sha2-"]
        .iter()
        .any(|prefix| key.starts_with(prefix));
    if one_line && known {
        Ok(())
    } else {
        Err(LabError::Env(
            "the SSH public key must be a single `ssh-...` line".into(),
        ))
    }
}

fn check_package(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"@._+-".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(LabError::Env(format!("invalid package name `{name}`")))
    }
}

fn check_mirror(url: &str) -> Result<()> {
    let ok = url.starts_with("https://")
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-:$".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(LabError::Env(format!("invalid mirror URL `{url}`")))
    }
}

/// JSON string literal (valid as a YAML double-quoted scalar).
fn quote(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// POSIX single-quoted shell word.
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn write(path: &Path, text: &str) -> Result<()> {
    fs::write(path, text)
        .map_err(|err| LabError::Env(format!("cannot write {}: {err}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "ssh-ed25519 AAAAC3Nza lab@kailos";

    // verifies: SPEC-0005/AC-16
    #[test]
    fn archive_mirror_uses_the_date_path() {
        assert_eq!(
            archive_mirror("2026-12-01").unwrap(),
            "https://archive.archlinux.org/repos/2026/12/01/$repo/os/$arch"
        );
        assert!(archive_mirror("2026/12/01").is_err());
        assert!(archive_mirror("2026-12-0x").is_err());
    }

    // verifies: internal — seed content
    #[test]
    fn plain_seed_has_the_user_and_the_key_only() {
        let text = user_data(&SeedSpec {
            ssh_pubkey: KEY.into(),
            provision: None,
        })
        .unwrap();
        assert!(text.starts_with("#cloud-config\n"));
        assert!(text.contains(KEY));
        assert!(!text.contains("poweroff"));
    }

    // verifies: SPEC-0006/AC-5
    #[test]
    fn provisioning_writes_the_vm_marker() {
        let script = provision_script(
            &Provision {
                mirror: None,
                packages: guest_packages(),
            },
            KEY,
        )
        .unwrap();
        assert!(script.contains("echo kailos-lab > /etc/kailos-lab-vm\n"));
        assert!(script.contains("chown root:root /etc/kailos-lab-vm\n"));
        assert!(script.contains("chmod 0644 /etc/kailos-lab-vm\n"));
    }

    // verifies: internal — seed input validation
    #[test]
    fn hostile_input_is_refused() {
        let spec = |key: &str, pkg: &str, mirror: &str| SeedSpec {
            ssh_pubkey: key.into(),
            provision: Some(Provision {
                mirror: Some(mirror.into()),
                packages: vec![pkg.into()],
            }),
        };
        let good = "https://archive.archlinux.org/repos/2026/12/01/$repo/os/$arch";
        assert!(user_data(&spec(KEY, "sudo", good)).is_ok());
        assert!(user_data(&spec("ssh-ed25519 A\nruncmd: x", "sudo", good)).is_err());
        assert!(user_data(&spec(KEY, "sudo; reboot", good)).is_err());
        assert!(user_data(&spec(KEY, "--overwrite", good)).is_err());
        assert!(user_data(&spec(KEY, "sudo", "http://evil/$repo")).is_err());
        assert!(user_data(&spec(KEY, "sudo", "https://x/'; reboot #")).is_err());
    }
}
