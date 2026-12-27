//! VM lifecycle: one directory per VM, a disk overlay on the ready image.
//!
//! State is the directory `vms/<name>/`. A VM is an *orphan* when its
//! directory has no `meta.json` (creation interrupted) or keeps a pid file
//! whose process is dead (QEMU crashed); `rm` and `list` remove orphans.

pub mod meta;
pub mod procs;
pub mod testing;

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::Limits;
use crate::error::{LabError, Result};
use crate::exec::Runner;
use crate::kvm;
use crate::limits::{self, Request};
use crate::paths::Paths;
use crate::qemu::{self, Launch};
use crate::qmp::Qmp;
use meta::Meta;
use procs::{Procs, Signal};

/// OVMF variables template copied into every VM.
pub const OVMF_VARS_TEMPLATE: &str = "/usr/share/edk2/x64/OVMF_VARS.4m.fd";
/// Disk space reserved for the growth of a new VM, counted against `disk_gb`.
/// The disk can grow up to 8 GiB and the Hyprland scenario writes about 2 GiB.
pub const NEW_VM_RESERVE_BYTES: u64 = 3 << 30;

/// File of the VM directory that marks a VM created without a display device.
const NO_DISPLAY: &str = "no-display";
const POLL: Duration = Duration::from_millis(100);
const START_TIMEOUT: Duration = Duration::from_secs(10);
const QUIT_TIMEOUT: Duration = Duration::from_secs(15);
const SIGNAL_TIMEOUT: Duration = Duration::from_secs(5);

/// Everything needed to build the QEMU command line of a VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmSpec {
    /// VM name (validated by [`crate::paths::validate_name`]).
    pub name: String,
    /// Memory in MiB.
    pub memory_mb: u32,
    /// Number of CPUs.
    pub cpus: u32,
}

/// Summary of an existing VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmInfo {
    /// VM name.
    pub name: String,
    /// Whether its QEMU process is running.
    pub running: bool,
    /// Host port (127.0.0.1) forwarded to the guest SSH port.
    pub ssh_port: u16,
}

/// Result of [`Ctx::list`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// Healthy VMs, sorted by name.
    pub vms: Vec<VmInfo>,
    /// Orphans found and removed.
    pub orphans_removed: Vec<String>,
}

/// The collaborators of every VM operation.
pub struct Ctx<'a> {
    /// Data and output roots.
    pub paths: &'a Paths,
    /// Runs `qemu-img` and `qemu-system-x86_64`.
    pub runner: &'a dyn Runner,
    /// Process liveness and signals.
    pub procs: &'a dyn Procs,
    /// KVM device checked before anything is created or started.
    pub kvm_device: PathBuf,
    /// OVMF variables template.
    pub ovmf_vars: PathBuf,
}

fn env_err(what: &str, err: impl std::fmt::Display) -> LabError {
    LabError::Env(format!("{what}: {err}"))
}

impl<'a> Ctx<'a> {
    /// A context with the real KVM device and OVMF template.
    pub fn new(paths: &'a Paths, runner: &'a dyn Runner, procs: &'a dyn Procs) -> Self {
        Self {
            paths,
            runner,
            procs,
            kvm_device: PathBuf::from(kvm::DEVICE),
            ovmf_vars: PathBuf::from(OVMF_VARS_TEMPLATE),
        }
    }

    /// Create a VM: KVM check, lock, orphan cleanup, limits, then the VM
    /// directory with a disk overlay on `ready` (never written), a copy of the
    /// UEFI variables and `meta.json`. Nothing is left behind on failure.
    pub fn create(&self, spec: &VmSpec, ready: &Path, limits: &Limits) -> Result<VmInfo> {
        self.create_with_display(spec, ready, limits, true)
    }

    /// [`Ctx::create`] with the choice of the display device: `false` starts
    /// the VM with `-vga none`.
    pub fn create_with_display(
        &self,
        spec: &VmSpec,
        ready: &Path,
        limits: &Limits,
        display: bool,
    ) -> Result<VmInfo> {
        kvm::check_device(&self.kvm_device)?;
        let dir = self.paths.vm_dir(&spec.name)?;
        let _lock = limits::lock(self.paths)?;
        self.clean_orphans()?;
        if dir.exists() {
            return Err(LabError::Usage(format!(
                "VM `{}` already exists",
                spec.name
            )));
        }
        let request = Request {
            memory_mb: spec.memory_mb,
            cpus: spec.cpus,
            disk_bytes: NEW_VM_RESERVE_BYTES,
        };
        limits::check(limits, self.paths, &request)?;
        let meta = Meta {
            name: spec.name.clone(),
            memory_mb: spec.memory_mb,
            cpus: spec.cpus,
            ssh_port: meta::free_port()?,
            ready_image: ready.to_path_buf(),
        };
        self.populate(&dir, &meta, display).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&dir);
        })?;
        Ok(VmInfo {
            name: meta.name,
            running: false,
            ssh_port: meta.ssh_port,
        })
    }

    fn populate(&self, dir: &Path, meta: &Meta, display: bool) -> Result<()> {
        if !meta.ready_image.is_file() {
            return Err(LabError::Env(format!(
                "ready image {} is missing: run `kailos-lab image update`",
                meta.ready_image.display()
            )));
        }
        std::fs::create_dir_all(self.paths.vms_dir())
            .map_err(|e| env_err("cannot create vms dir", e))?;
        std::fs::create_dir(dir).map_err(|e| env_err("cannot create the VM directory", e))?;
        let args = overlay_args(&meta.ready_image, &self.paths.disk(&meta.name)?);
        let out = self.runner.run("qemu-img", &args)?;
        if !out.status.success() {
            return Err(env_err(
                "qemu-img create failed",
                String::from_utf8_lossy(&out.stderr).trim(),
            ));
        }
        std::fs::copy(&self.ovmf_vars, self.paths.vars(&meta.name)?)
            .map_err(|e| env_err("cannot copy the UEFI variables", e))?;
        if !display {
            std::fs::write(dir.join(NO_DISPLAY), b"")
                .map_err(|e| env_err("cannot record the missing display", e))?;
        }
        meta.write(&self.paths.meta(&meta.name)?)
    }

    /// Pid of the QEMU process of `name` if the pid file exists (it may be dead).
    fn pid_of(&self, name: &str) -> Result<Option<u32>> {
        let text = std::fs::read_to_string(self.paths.pid_file(name)?).ok();
        Ok(text
            .and_then(|t| t.trim().parse::<u32>().ok())
            .filter(|pid| *pid > 1))
    }

    /// Whether `pid` is the live QEMU process of `name`.
    fn alive(&self, name: &str, pid: u32) -> Result<bool> {
        Ok(self.procs.alive(pid, &self.paths.pid_file(name)?))
    }

    /// Whether the QEMU process of `name` is alive.
    pub fn is_running(&self, name: &str) -> Result<bool> {
        match self.pid_of(name)? {
            Some(pid) => self.alive(name, pid),
            None => Ok(false),
        }
    }

    /// The live QEMU pid of `name`, if any.
    fn live_pid(&self, name: &str) -> Result<Option<u32>> {
        match self.pid_of(name)? {
            Some(pid) if self.alive(name, pid)? => Ok(Some(pid)),
            _ => Ok(None),
        }
    }

    /// Metadata of an existing VM (`NotFound` otherwise).
    pub fn meta(&self, name: &str) -> Result<Meta> {
        let path = self.paths.meta(name)?;
        if !path.is_file() {
            return Err(LabError::NotFound(format!("VM `{name}`")));
        }
        Meta::read(&path)
    }

    /// Metadata of a VM that must not be running (snapshots need it stopped).
    pub fn stopped_meta(&self, name: &str) -> Result<Meta> {
        let meta = self.meta(name)?;
        if self.is_running(name)? {
            return Err(LabError::Usage(format!(
                "VM `{name}` is running: stop it first"
            )));
        }
        Ok(meta)
    }

    /// Start a VM and wait for its pid file.
    pub fn start(&self, name: &str) -> Result<()> {
        kvm::check_device(&self.kvm_device)?;
        let mut meta = self.meta(name)?;
        if self.is_running(name)? {
            return Err(LabError::Usage(format!("VM `{name}` is already running")));
        }
        if !meta::port_is_free(meta.ssh_port) {
            meta.ssh_port = meta::free_port()?;
            meta.write(&self.paths.meta(name)?)?;
        }
        let _ = std::fs::remove_file(self.paths.pid_file(name)?);
        let _ = std::fs::remove_file(self.paths.qmp_sock(name)?);
        let launch = self.launch_of(&meta)?;
        let out = self
            .runner
            .run("qemu-system-x86_64", &qemu::launch_args(&launch))?;
        if !out.status.success() {
            return Err(env_err(
                "qemu failed to start",
                String::from_utf8_lossy(&out.stderr).trim(),
            ));
        }
        self.wait_for(START_TIMEOUT, || self.is_running(name))
            .then_some(())
            .ok_or_else(|| LabError::Env(format!("VM `{name}` did not start: see its serial log")))
    }

    /// The QEMU launch parameters of an existing VM.
    fn launch_of(&self, meta: &Meta) -> Result<Launch> {
        let no_display = self.paths.vm_dir(&meta.name)?.join(NO_DISPLAY).exists();
        Ok(Launch {
            display: !no_display,
            ..Launch::new(&meta.spec(), self.paths, meta.ssh_port)
        })
    }

    /// Stop a VM: QMP `quit`, then SIGTERM, then SIGKILL. A stopped VM is fine.
    pub fn stop(&self, name: &str) -> Result<()> {
        self.meta(name)?;
        if let Some(pid) = self.live_pid(name)? {
            self.terminate(name, pid)?;
        }
        let _ = std::fs::remove_file(self.paths.pid_file(name)?);
        let _ = std::fs::remove_file(self.paths.qmp_sock(name)?);
        Ok(())
    }

    fn terminate(&self, name: &str, pid: u32) -> Result<()> {
        let sock = self.paths.qmp_sock(name)?;
        if sock.exists()
            && Qmp::connect(&sock).and_then(|mut q| q.quit()).is_ok()
            && self.wait_dead(name, pid, QUIT_TIMEOUT)
        {
            return Ok(());
        }
        self.kill(name, pid)
    }

    /// SIGTERM, then SIGKILL; fails if the process survives both.
    fn kill(&self, name: &str, pid: u32) -> Result<()> {
        for signal in [Signal::Term, Signal::Kill] {
            self.procs.signal(pid, signal)?;
            if self.wait_dead(name, pid, SIGNAL_TIMEOUT) {
                return Ok(());
            }
        }
        Err(LabError::Env(format!("process {pid} survives SIGKILL")))
    }

    fn wait_dead(&self, name: &str, pid: u32, timeout: Duration) -> bool {
        self.wait_for(timeout, || Ok(!self.alive(name, pid)?))
    }

    fn wait_for(&self, timeout: Duration, mut done: impl FnMut() -> Result<bool>) -> bool {
        let start = Instant::now();
        loop {
            if done().unwrap_or(false) {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            sleep(POLL);
        }
    }

    /// Remove a VM (process and directory, AC-10) and every orphan; returns
    /// the orphans removed.
    pub fn rm(&self, name: &str) -> Result<Vec<String>> {
        let dir = self.paths.vm_dir(name)?;
        let _lock = limits::lock(self.paths)?;
        if !dir.is_dir() {
            return Err(LabError::NotFound(format!("VM `{name}`")));
        }
        self.remove_dir(name, &dir)?;
        self.clean_orphans()
    }

    fn remove_dir(&self, name: &str, dir: &Path) -> Result<()> {
        if let Some(pid) = self.live_pid(name)? {
            self.kill(name, pid)?;
        }
        std::fs::remove_dir_all(dir)
            .map_err(|e| env_err(&format!("cannot remove {}", dir.display()), e))
    }

    fn is_orphan(&self, name: &str) -> Result<bool> {
        if !self.paths.meta(name)?.is_file() {
            return Ok(true);
        }
        match self.pid_of(name)? {
            Some(pid) => Ok(!self.alive(name, pid)?),
            None => Ok(false),
        }
    }

    /// Names of the VM directories, sorted; invalid names are ignored.
    fn vm_names(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.paths.vms_dir()) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| crate::paths::validate_name(n).is_ok())
            .collect();
        names.sort();
        names
    }

    /// Remove orphans; call it holding the data lock.
    fn clean_orphans(&self) -> Result<Vec<String>> {
        let mut removed = Vec::new();
        for name in self.vm_names() {
            if self.is_orphan(&name)? {
                self.remove_dir(&name, &self.paths.vm_dir(&name)?)?;
                removed.push(name);
            }
        }
        Ok(removed)
    }

    /// List the VMs, removing orphans first.
    pub fn list(&self) -> Result<Listing> {
        let orphans_removed = if self.paths.vms_dir().is_dir() {
            let _lock = limits::lock(self.paths)?;
            self.clean_orphans()?
        } else {
            Vec::new()
        };
        let mut vms = Vec::new();
        for name in self.vm_names() {
            let meta = self.meta(&name)?;
            vms.push(VmInfo {
                running: self.is_running(&name)?,
                ssh_port: meta.ssh_port,
                name,
            });
        }
        Ok(Listing {
            vms,
            orphans_removed,
        })
    }
}

/// Arguments of `qemu-img create` for the overlay of a VM; the last one is the
/// only file written, and it lives in the VM directory (AC-3).
pub fn overlay_args(ready: &Path, disk: &Path) -> Vec<String> {
    let mut args: Vec<String> = ["create", "-f", "qcow2", "-b"].map(String::from).to_vec();
    args.push(ready.display().to_string());
    args.extend(["-F", "qcow2"].map(String::from));
    args.push(disk.display().to_string());
    args
}

#[cfg(test)]
mod tests {
    use super::testing::{FakeProcs, TempDir};
    use super::*;
    use crate::exec::testing::FakeRunner;

    struct Bed {
        dir: TempDir,
        paths: Paths,
        ready: PathBuf,
    }

    fn bed() -> Bed {
        let dir = TempDir::new("vm");
        let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
        let ready = dir.path().join("ready.qcow2");
        std::fs::write(&ready, b"ready").unwrap();
        std::fs::write(dir.path().join("vars.fd"), b"vars").unwrap();
        std::fs::write(dir.path().join("kvm"), b"").unwrap();
        Bed { dir, paths, ready }
    }

    fn ctx<'a>(b: &'a Bed, runner: &'a FakeRunner, procs: &'a FakeProcs) -> Ctx<'a> {
        Ctx {
            paths: &b.paths,
            runner,
            procs,
            kvm_device: b.dir.path().join("kvm"),
            ovmf_vars: b.dir.path().join("vars.fd"),
        }
    }

    fn spec(name: &str) -> VmSpec {
        VmSpec {
            name: name.into(),
            memory_mb: 1024,
            cpus: 2,
        }
    }

    // verifies: SPEC-0006/AC-2
    #[test]
    fn a_vm_created_without_display_starts_with_vga_none() {
        let b = bed();
        let (runner, procs) = (FakeRunner::new(), FakeProcs::new());
        let c = ctx(&b, &runner, &procs);
        let limits = Limits::default();
        c.create_with_display(&spec("a"), &b.ready, &limits, false)
            .unwrap();
        c.create(&spec("b"), &b.ready, &limits).unwrap();
        let vga = |name: &str| {
            let launch = c.launch_of(&c.meta(name).unwrap()).unwrap();
            let args = qemu::launch_args(&launch);
            let at = args.iter().position(|a| a == "-vga").unwrap();
            args[at + 1].clone()
        };
        assert_eq!(vga("a"), "none");
        assert_eq!(vga("b"), "std");
    }

    // verifies: SPEC-0005/AC-3
    #[test]
    fn ready_image_is_never_a_write_target() {
        let b = bed();
        let (runner, procs) = (FakeRunner::new(), FakeProcs::new());
        let c = ctx(&b, &runner, &procs);
        c.create(&spec("a"), &b.ready, &Limits::default()).unwrap();
        let calls = runner.calls();
        assert_eq!(calls.len(), 1);
        let args = &calls[0].args;
        let target = PathBuf::from(args.last().unwrap());
        assert!(target.starts_with(b.paths.vm_dir("a").unwrap()));
        assert_eq!(
            args[args.iter().position(|a| a == "-b").unwrap() + 1],
            b.ready.display().to_string()
        );
        assert_eq!(std::fs::read(&b.ready).unwrap(), b"ready");
    }

    // verifies: SPEC-0005/AC-10
    #[test]
    fn rm_kills_the_process_and_removes_the_directory() {
        let b = bed();
        let (runner, procs) = (FakeRunner::new(), FakeProcs::new().with_alive(4242));
        let c = ctx(&b, &runner, &procs);
        c.create(&spec("a"), &b.ready, &Limits::default()).unwrap();
        std::fs::write(b.paths.pid_file("a").unwrap(), "4242\n").unwrap();
        c.rm("a").unwrap();
        assert!(!b.paths.vm_dir("a").unwrap().exists());
        assert_eq!(procs.signals(), [(4242, Signal::Term)]);
        assert!(matches!(c.rm("a"), Err(LabError::NotFound(_))));
    }

    // verifies: SPEC-0005/AC-10
    #[test]
    fn orphans_are_removed_by_rm_and_list() {
        let b = bed();
        let (runner, procs) = (FakeRunner::new(), FakeProcs::new().with_alive(7));
        let c = ctx(&b, &runner, &procs);
        let l = Limits {
            max_vms: 9,
            ..Limits::default()
        };
        for n in ["live", "crashed", "gone"] {
            c.create(&spec(n), &b.ready, &l).unwrap();
        }
        std::fs::write(b.paths.pid_file("live").unwrap(), "7").unwrap();
        std::fs::write(b.paths.pid_file("crashed").unwrap(), "8").unwrap();
        std::fs::remove_file(b.paths.meta("gone").unwrap()).unwrap();
        let listing = c.list().unwrap();
        assert_eq!(listing.orphans_removed, ["crashed", "gone"]);
        assert_eq!(listing.vms.len(), 1);
        assert!(listing.vms[0].running);
        std::fs::create_dir_all(b.paths.vm_dir("half").unwrap()).unwrap();
        let others = c.create(&spec("b"), &b.ready, &l);
        assert!(others.is_ok());
        assert!(!b.paths.vm_dir("half").unwrap().exists());
    }

    // verifies: internal — cleanup after a failed creation
    #[test]
    fn failed_create_leaves_no_directory() {
        let b = bed();
        let (runner, procs) = (FakeRunner::new(), FakeProcs::new());
        runner.push_failure(1, "boom");
        let err = ctx(&b, &runner, &procs).create(&spec("a"), &b.ready, &Limits::default());
        assert!(matches!(err, Err(LabError::Env(_))));
        assert!(!b.paths.vm_dir("a").unwrap().exists());
    }
}
