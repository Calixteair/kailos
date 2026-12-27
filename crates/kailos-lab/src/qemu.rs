//! QEMU command line. The VM is headless (`-display none`, with a virtual
//! `-vga std` card unless the scenario asks for none), reachable only
//! through ports forwarded on `127.0.0.1`, and shares no host folder.

use std::path::PathBuf;

use crate::paths::Paths;
use crate::vm::VmSpec;

/// Read-only UEFI code (Arch `edk2-ovmf`).
pub const OVMF_CODE: &str = "/usr/share/edk2/x64/OVMF_CODE.4m.fd";
/// Host port forwarded to the guest SSH port when none is given.
pub const DEFAULT_SSH_PORT: u16 = 2222;

/// Everything the QEMU command line of one VM depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// VM name.
    pub name: String,
    /// Memory in MiB.
    pub memory_mb: u32,
    /// Number of CPUs.
    pub cpus: u32,
    /// qcow2 overlay used as the system disk.
    pub disk: PathBuf,
    /// Writable per-VM UEFI variables file.
    pub vars: PathBuf,
    /// Optional cidata seed ISO, attached read-only.
    pub seed: Option<PathBuf>,
    /// QMP unix socket.
    pub qmp_sock: PathBuf,
    /// File receiving the serial console.
    pub serial_log: PathBuf,
    /// File receiving the QEMU process id.
    pub pid_file: PathBuf,
    /// Host port (on 127.0.0.1) forwarded to guest port 22.
    pub ssh_port: u16,
    /// Whether the VM has a display device (`-vga std`); else `-vga none`.
    pub display: bool,
}

impl Launch {
    /// Launch parameters of a VM using the standard layout under `paths`.
    /// The name is not validated here; callers validate it with
    /// [`crate::paths::validate_name`].
    pub fn new(spec: &VmSpec, paths: &Paths, ssh_port: u16) -> Self {
        let dir = paths.vms_dir().join(&spec.name);
        Self {
            name: spec.name.clone(),
            memory_mb: spec.memory_mb,
            cpus: spec.cpus,
            disk: dir.join("disk.qcow2"),
            vars: dir.join("vars.fd"),
            seed: None,
            qmp_sock: dir.join("qmp.sock"),
            serial_log: dir.join("serial.log"),
            pid_file: dir.join("qemu.pid"),
            ssh_port,
            display: true,
        }
    }
}

/// Build the QEMU arguments of a VM with the standard layout and
/// [`DEFAULT_SSH_PORT`]: always `-display none`, ports forwarded on
/// `127.0.0.1` only, no shared folder.
pub fn args(spec: &VmSpec) -> Vec<String> {
    launch_args(&Launch::new(spec, &Paths::from_env(), DEFAULT_SSH_PORT))
}

/// Build the QEMU arguments of a fully described launch.
pub fn launch_args(l: &Launch) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let mut push = |items: &[String]| a.extend_from_slice(items);
    let s = |v: &str| v.to_string();
    push(&[s("-name"), l.name.clone()]);
    push(&[s("-accel"), s("kvm"), s("-cpu"), s("host")]);
    push(&[s("-m"), l.memory_mb.to_string()]);
    push(&[s("-smp"), l.cpus.to_string()]);
    push(&[s("-machine"), s("q35")]);
    push(&[
        s("-drive"),
        format!("if=pflash,format=raw,unit=0,readonly=on,file={OVMF_CODE}"),
    ]);
    push(&[
        s("-drive"),
        format!("if=pflash,format=raw,unit=1,file={}", l.vars.display()),
    ]);
    push(&[
        s("-drive"),
        format!("if=virtio,format=qcow2,file={}", l.disk.display()),
    ]);
    if let Some(seed) = &l.seed {
        push(&[
            s("-drive"),
            format!(
                "if=virtio,format=raw,media=cdrom,readonly=on,file={}",
                seed.display()
            ),
        ]);
    }
    push(&[s("-device"), s("virtio-net-pci,netdev=net0")]);
    push(&[
        s("-netdev"),
        format!("user,id=net0,hostfwd=tcp:127.0.0.1:{}-:22", l.ssh_port),
    ]);
    let vga = if l.display { "std" } else { "none" };
    push(&[s("-display"), s("none"), s("-vga"), s(vga)]);
    push(&[
        s("-qmp"),
        format!("unix:{},server=on,wait=off", l.qmp_sock.display()),
    ]);
    push(&[s("-serial"), format!("file:{}", l.serial_log.display())]);
    push(&[
        s("-daemonize"),
        s("-pidfile"),
        l.pid_file.display().to_string(),
    ]);
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs() -> Vec<Launch> {
        let paths = Paths::new("/data", "/out");
        [("a", 1024, 1, 2222), ("web-1", 4096, 4, 40022)]
            .iter()
            .enumerate()
            .map(|(i, (name, memory_mb, cpus, port))| {
                let spec = VmSpec {
                    name: (*name).into(),
                    memory_mb: *memory_mb,
                    cpus: *cpus,
                };
                let mut l = Launch::new(&spec, &paths, *port);
                if i == 1 {
                    l.seed = Some(PathBuf::from("/data/vms/web-1/seed.iso"));
                }
                l
            })
            .collect()
    }

    fn value_after<'a>(a: &'a [String], flag: &str) -> Vec<&'a str> {
        a.windows(2)
            .filter(|w| w[0] == flag)
            .map(|w| w[1].as_str())
            .collect()
    }

    // verifies: SPEC-0005/AC-11
    #[test]
    fn display_is_none_and_nothing_else_shows_the_screen() {
        for l in specs() {
            let a = launch_args(&l);
            assert_eq!(value_after(&a, "-display"), ["none"]);
            assert_eq!(a.iter().filter(|x| *x == "-display").count(), 1);
            for banned in ["-vnc", "-spice", "-curses", "-sdl", "-nographic"] {
                assert!(!a.iter().any(|x| x == banned), "{banned} in {a:?}");
            }
            assert!(
                !a.iter()
                    .any(|x| x.starts_with("-display=") || x.contains("gtk"))
            );
        }
    }

    // verifies: SPEC-0005/AC-12
    #[test]
    fn forwards_are_loopback_only_and_nothing_is_shared() {
        for l in specs() {
            let a = launch_args(&l);
            let netdevs = value_after(&a, "-netdev");
            assert_eq!(netdevs.len(), 1);
            for nd in netdevs {
                let forwards: Vec<&str> = nd
                    .split(',')
                    .filter(|p| p.starts_with("hostfwd="))
                    .collect();
                assert!(!forwards.is_empty());
                for f in forwards {
                    assert!(f.starts_with("hostfwd=tcp:127.0.0.1:"), "{f}");
                }
            }
            for banned in ["-virtfs", "-fsdev", "-nic"] {
                assert!(!a.iter().any(|x| x == banned), "{banned} in {a:?}");
            }
            assert!(
                !a.iter()
                    .any(|x| x.contains("9p") || x.contains("mount_tag"))
            );
            for d in value_after(&a, "-drive") {
                let file = d.split("file=").nth(1).unwrap_or_default();
                assert!(file.starts_with("/usr/share/edk2/") || file.starts_with("/data/vms/"));
            }
        }
    }

    // verifies: internal — QEMU command line pieces
    #[test]
    fn standard_pieces_are_present() {
        let a = launch_args(&specs()[1]);
        assert_eq!(value_after(&a, "-m"), ["4096"]);
        assert_eq!(value_after(&a, "-smp"), ["4"]);
        assert_eq!(value_after(&a, "-cpu"), ["host"]);
        assert_eq!(value_after(&a, "-accel"), ["kvm"]);
        assert_eq!(
            value_after(&a, "-qmp"),
            ["unix:/data/vms/web-1/qmp.sock,server=on,wait=off"]
        );
        assert_eq!(value_after(&a, "-pidfile"), ["/data/vms/web-1/qemu.pid"]);
        assert!(a.iter().any(|x| x == "-daemonize"));
        assert_eq!(value_after(&a, "-drive").len(), 4);
        assert_eq!(value_after(&launch_args(&specs()[0]), "-drive").len(), 3);
    }

    // verifies: SPEC-0006/AC-2
    #[test]
    fn display_false_replaces_the_vga_card_by_none() {
        let mut l = specs().remove(0);
        assert_eq!(value_after(&launch_args(&l), "-vga"), ["std"]);
        l.display = false;
        let a = launch_args(&l);
        assert_eq!(value_after(&a, "-vga"), ["none"]);
        assert_eq!(value_after(&a, "-display"), ["none"]);
    }

    // verifies: internal — QEMU command line pieces
    #[test]
    fn default_args_use_the_default_port() {
        let spec = VmSpec {
            name: "x".into(),
            memory_mb: 512,
            cpus: 1,
        };
        let a = args(&spec);
        assert!(value_after(&a, "-netdev")[0].contains("127.0.0.1:2222-:22"));
    }
}
