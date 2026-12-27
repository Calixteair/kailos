//! Process liveness and signals behind a trait, so tests need no real process.

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::exec::{Runner, SystemRunner};

/// Signals the lab sends to QEMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Ask politely (`SIGTERM`).
    Term,
    /// Force (`SIGKILL`).
    Kill,
}

impl Signal {
    fn flag(self) -> &'static str {
        match self {
            Self::Term => "-TERM",
            Self::Kill => "-KILL",
        }
    }
}

/// What the lab needs to know about, and do to, processes.
pub trait Procs {
    /// Whether `pid` is the live QEMU process of the VM whose pid file is
    /// `pid_file` (QEMU's command line names it: `-pidfile <path>`).
    fn alive(&self, pid: u32, pid_file: &Path) -> bool;
    /// Send `signal` to `pid`.
    fn signal(&self, pid: u32, signal: Signal) -> Result<()>;
}

/// [`Procs`] reading a `/proc` tree (the real one, or a fake root in tests).
#[derive(Debug, Clone)]
pub struct ProcTable {
    root: PathBuf,
}

impl ProcTable {
    /// Read processes under `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl Default for ProcTable {
    fn default() -> Self {
        Self::new("/proc")
    }
}

impl Procs for ProcTable {
    /// Alive means: the entry exists, it is not a zombie, and it runs `qemu`
    /// with this VM's pid file on its command line (a recycled pid of another
    /// program, or the QEMU of another VM, does not count).
    fn alive(&self, pid: u32, pid_file: &Path) -> bool {
        let dir = self.root.join(pid.to_string());
        let Ok(stat) = std::fs::read_to_string(dir.join("stat")) else {
            return false;
        };
        let state = stat
            .rsplit_once(')')
            .and_then(|(_, rest)| rest.trim().chars().next());
        if matches!(state, Some('Z' | 'X') | None) {
            return false;
        }
        let needle = pid_file.to_string_lossy();
        std::fs::read(dir.join("cmdline")).is_ok_and(|cmd| {
            let mut args = cmd.split(|b| *b == 0).map(String::from_utf8_lossy);
            args.next().is_some_and(|program| program.contains("qemu"))
                && args.any(|arg| arg == needle)
        })
    }

    fn signal(&self, pid: u32, signal: Signal) -> Result<()> {
        SystemRunner
            .run("kill", &[signal.flag().to_string(), pid.to_string()])
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::testing::TempDir;

    fn fake_proc(root: &std::path::Path, pid: u32, state: &str, cmdline: &str) {
        let dir = root.join(pid.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("stat"),
            format!("{pid} (qemu-system-x86) {state} 1 1"),
        )
        .unwrap();
        std::fs::write(dir.join("cmdline"), cmdline).unwrap();
    }

    // verifies: internal — pid liveness parsing of /proc, no criterion of its own
    #[test]
    fn alive_needs_a_running_qemu_of_this_vm() {
        let root = TempDir::new("proc");
        let own = "/data/vms/a/qemu.pid";
        let cmd =
            |pidfile: &str| format!("qemu-system-x86_64\0-display\0none\0-pidfile\0{pidfile}");
        fake_proc(root.path(), 10, "S", &cmd(own));
        fake_proc(root.path(), 11, "Z", &cmd(own));
        fake_proc(root.path(), 12, "S", "sleep\0-n");
        fake_proc(root.path(), 14, "S", &cmd("/data/vms/b/qemu.pid"));
        fake_proc(root.path(), 15, "S", &format!("sleep\0{own}"));
        let table = ProcTable::new(root.path());
        let own = Path::new(own);
        assert!(table.alive(10, own));
        assert!(!table.alive(11, own), "zombie");
        assert!(!table.alive(12, own), "recycled pid");
        assert!(!table.alive(13, own), "missing");
        assert!(!table.alive(14, own), "QEMU of another VM");
        assert!(!table.alive(15, own), "not QEMU");
    }
}
