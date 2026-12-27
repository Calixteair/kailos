//! The lab as one object: the VM operations that commands and scenarios share.

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::config::LabConfig;
use crate::error::{LabError, Result};
use crate::exec::Clock;
use crate::guest::{self, GuestOutput};
use crate::image;
use crate::image_check;
use crate::kvm;
use crate::paths::validate_name;
use crate::qmp::Qmp;
use crate::scenario::{self, Bed, RunOutcome, Scenario};
use crate::snap;
use crate::vm::{Ctx, VmInfo, VmSpec};

/// Memory of a new VM when none is asked for, capped by the limit.
pub const DEFAULT_MEMORY_MB: u32 = 2048;
/// CPUs of a new VM when none is asked for, capped by the limit.
pub const DEFAULT_CPUS: u32 = 2;
/// Time a new VM gets to answer over SSH (`new`).
pub const SSH_WAIT_NEW: Duration = Duration::from_secs(180);
/// Name of the screenshot taken when a step fails.
const LAST_SHOT: &str = "shot-last.png";
const SERIAL_TAIL_LINES: usize = 40;

/// What a new VM is asked to be; `None` takes the default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewOptions {
    /// VM name, generated when absent.
    pub name: Option<String>,
    /// Memory in MiB.
    pub memory_mb: Option<u32>,
    /// Number of CPUs.
    pub cpus: Option<u32>,
    /// Whether the VM has a display device; `None` takes the default (yes).
    pub display: Option<bool>,
}

/// Create the directory that holds `path`.
fn ensure_parent(path: &Path) -> Result<()> {
    match path.parent() {
        Some(dir) => std::fs::create_dir_all(dir)
            .map_err(|e| LabError::Env(format!("cannot create {}: {e}", dir.display()))),
        None => Ok(()),
    }
}

/// A failed scenario run, with what was kept for the diagnosis.
#[derive(Debug)]
pub struct RunFailure {
    /// Why the run failed.
    pub error: LabError,
    /// Names of the VM and the saved files (host paths).
    pub data: Value,
}

impl From<LabError> for RunFailure {
    fn from(error: LabError) -> Self {
        Self {
            error,
            data: Value::Null,
        }
    }
}

/// Configuration, clock and VM context of one invocation.
pub struct Lab<'a> {
    /// Paths, runner and process table.
    pub ctx: Ctx<'a>,
    /// Content of `lab/lab.toml`.
    pub cfg: &'a LabConfig,
    /// Time source of the image age.
    pub clock: &'a dyn Clock,
}

/// A name for a new VM: `prefix` (cleaned) and eight hex digits of the time and pid.
pub fn fresh_name(prefix: &str, now: SystemTime) -> String {
    let millis = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let mixed = (millis ^ (u128::from(std::process::id()) << 20)) & 0xffff_ffff;
    let clean: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(20)
        .collect();
    format!("{}-{mixed:08x}", clean.trim_matches('-'))
}

impl Lab<'_> {
    /// Host path (`out/lab/...`) of a file under the output root.
    pub fn host_path(&self, path: &Path) -> String {
        self.ctx.paths.host_path(path)
    }

    /// The path inside the container of a host path given by
    /// [`Lab::host_path`]; any other path is returned as it is.
    fn container_path(&self, host: &str) -> PathBuf {
        match host.strip_prefix("out/lab/") {
            Some(rel) => self.ctx.paths.out().join(rel),
            None => PathBuf::from(host),
        }
    }

    /// Refresh the ready image when needed; returns its path.
    pub fn update_image(&self) -> Result<PathBuf> {
        kvm::check_device(&self.ctx.kvm_device)?;
        image::ensure_ready(self.ctx.paths, self.cfg, self.ctx.runner, self.clock)
    }

    /// Create a VM and start it (KVM first, then image, then limits).
    pub fn new_vm(&self, opts: &NewOptions) -> Result<VmInfo> {
        let name = match &opts.name {
            Some(name) => validate_name(name)?.to_string(),
            None => fresh_name("vm", self.clock.now()),
        };
        let limits = &self.cfg.limits;
        let spec = VmSpec {
            name,
            memory_mb: opts
                .memory_mb
                .unwrap_or(DEFAULT_MEMORY_MB.min(limits.memory_mb)),
            cpus: opts.cpus.unwrap_or(DEFAULT_CPUS.min(limits.cpus)),
        };
        let ready = self.update_image()?;
        let display = opts.display.unwrap_or(true);
        let info = self
            .ctx
            .create_with_display(&spec, &ready, limits, display)?;
        if let Err(err) = self.ctx.start(&spec.name) {
            let _ = self.ctx.rm(&spec.name);
            return Err(err);
        }
        Ok(VmInfo {
            running: true,
            ..info
        })
    }

    fn running(&self, vm: &str) -> Result<()> {
        self.ctx.meta(vm)?;
        if self.ctx.is_running(vm)? {
            Ok(())
        } else {
            Err(LabError::Usage(format!(
                "VM `{vm}` is not running: start it first"
            )))
        }
    }

    fn qmp(&self, vm: &str) -> Result<Qmp> {
        self.running(vm)?;
        Qmp::connect(&self.ctx.paths.qmp_sock(vm)?)
    }

    /// First free `shot-<n>.png` in the output directory of `vm`.
    fn next_shot(&self, vm: &str) -> Result<PathBuf> {
        let mut n = 1;
        loop {
            let path = self.ctx.paths.screenshot(vm, n)?;
            if !path.exists() {
                return Ok(path);
            }
            n += 1;
        }
    }

    /// Screenshot of the virtual display into `dest` (default: the next
    /// `shot-<n>.png` of the VM in the output directory; a relative `dest` is
    /// resolved under the output directory, the only place the container can
    /// write to). QEMU writes the file.
    pub fn shot(&self, vm: &str, dest: Option<&Path>) -> Result<PathBuf> {
        let mut qmp = self.qmp(vm)?;
        let dest = match dest {
            Some(path) if path.is_absolute() => path.to_path_buf(),
            Some(path) => self.ctx.paths.out().join(path),
            None => self.next_shot(vm)?,
        };
        ensure_parent(&dest)?;
        qmp.screendump(&dest)?;
        if dest.is_file() {
            Ok(dest)
        } else {
            Err(LabError::Env(format!(
                "QEMU did not write {}: is the directory writable?",
                dest.display()
            )))
        }
    }

    /// Press one key chord on the virtual keyboard.
    pub fn key(&self, vm: &str, keys: &[String]) -> Result<()> {
        self.qmp(vm)?.send_keys(keys)
    }

    /// Type a text on the virtual keyboard.
    pub fn type_text(&self, vm: &str, text: &str) -> Result<()> {
        self.qmp(vm)?.type_text(text)
    }

    /// Run a command in the guest.
    pub fn exec(&self, vm: &str, argv: &[String]) -> Result<GuestOutput> {
        guest::exec(&self.ctx, vm, argv, None)
    }

    /// Stop a VM, start it again and wait for SSH.
    pub fn restart(&self, vm: &str, timeout: Duration) -> Result<()> {
        self.ctx.stop(vm)?;
        self.ctx.start(vm)?;
        guest::wait_ssh(&self.ctx, vm, timeout)
    }

    /// Serial log and tail of the console of `vm`, copied to the output
    /// directory; returns the copy and the last lines.
    pub fn logs(&self, vm: &str) -> Result<(PathBuf, String)> {
        self.ctx.meta(vm)?;
        let from = self.ctx.paths.serial_log(vm)?;
        let text = std::fs::read(&from)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .map_err(|e| LabError::Env(format!("no serial log for `{vm}`: {e}")))?;
        let to = self.save_serial_log(vm)?;
        let lines: Vec<&str> = text.lines().collect();
        let tail = lines[lines.len().saturating_sub(SERIAL_TAIL_LINES)..].join("\n");
        Ok((to, tail))
    }

    fn save_serial_log(&self, vm: &str) -> Result<PathBuf> {
        let to = self.ctx.paths.out_serial_log(vm)?;
        ensure_parent(&to)?;
        std::fs::copy(self.ctx.paths.serial_log(vm)?, &to)
            .map_err(|e| LabError::Env(format!("cannot copy the serial log: {e}")))?;
        Ok(to)
    }

    /// Run `scenario` on a new VM; the VM is removed unless `keep`;
    /// `no_display` overrides `[vm] display`. Stops at the first failed step
    /// without a fallback; its serial log and a last screenshot are saved.
    pub fn run_scenario(
        &self,
        scenario: &Scenario,
        keep: bool,
        no_display: bool,
    ) -> std::result::Result<Value, RunFailure> {
        let opts = NewOptions {
            name: scenario.vm.name.clone(),
            memory_mb: scenario.vm.memory,
            cpus: scenario.vm.cpus,
            display: if no_display {
                Some(false)
            } else {
                scenario.vm.display
            },
        };
        let name = opts
            .name
            .clone()
            .unwrap_or_else(|| fresh_name(&scenario.name, self.clock.now()));
        let vm = self.new_vm(&NewOptions {
            name: Some(name),
            ..opts
        })?;
        let outcome = self.drive(scenario, &vm.name);
        if !keep && let Err(err) = self.ctx.rm(&vm.name) {
            eprintln!("kailos-lab: cannot remove VM `{}`: {err}", vm.name);
        }
        outcome.map(|run| {
            let steps: Vec<Value> = run
                .steps
                .into_iter()
                .map(|s| {
                    json!({
                        "name": s.name,
                        "output": s.output,
                        "recovered": s.recovered,
                        "error": s.error,
                        "fallback": s.fallback,
                    })
                })
                .collect();
            json!({ "vm": vm.name, "kept": keep, "steps": steps, "report": run.report })
        })
    }

    fn drive(&self, scenario: &Scenario, vm: &str) -> std::result::Result<RunOutcome, RunFailure> {
        match scenario::run_steps(self, vm, &scenario.steps) {
            Ok(run) => Ok(run),
            Err(error) => {
                let data = self.keep_evidence(vm, &error);
                Err(RunFailure { error, data })
            }
        }
    }

    /// Save the serial log and a last screenshot; names what was saved, with the
    /// log of the failed step (`failed_log`) when it has one.
    fn keep_evidence(&self, vm: &str, error: &LabError) -> Value {
        let serial = self.save_serial_log(vm).ok();
        let shot = self
            .ctx
            .paths
            .out_dir(vm)
            .map(|dir| dir.join(LAST_SHOT))
            .ok()
            .and_then(|path| self.shot(vm, Some(&path)).ok());
        let (step, failed_log) = match error {
            LabError::StepFailed { step, log, .. } => (Some(step.as_str()), log.as_deref()),
            _ => (None, None),
        };
        json!({
            "vm": vm,
            "step": step,
            "failed_log": failed_log,
            "serial_log": serial.map(|p| self.host_path(&p)),
            "screenshot": shot.map(|p| self.host_path(&p)),
        })
    }
}

impl Bed for Lab<'_> {
    fn exec(&self, vm: &str, argv: &[String], timeout: Duration) -> Result<GuestOutput> {
        guest::exec(&self.ctx, vm, argv, Some(timeout))
    }

    fn push(&self, vm: &str, src: &Path, dest: &str, timeout: Duration) -> Result<()> {
        guest::push(&self.ctx, vm, src, dest, timeout)
    }

    fn key(&self, vm: &str, keys: &[String]) -> Result<()> {
        Lab::key(self, vm, keys)
    }

    fn type_text(&self, vm: &str, text: &str) -> Result<()> {
        Lab::type_text(self, vm, text)
    }

    fn pull(&self, vm: &str, src: &str, label: &str, timeout: Duration) -> Result<String> {
        let dest = self
            .ctx
            .paths
            .out_dir(vm)?
            .join(format!("{}.png", validate_name(label)?));
        ensure_parent(&dest)?;
        guest::pull(&self.ctx, vm, src, &dest, timeout)?;
        Ok(self.host_path(&dest))
    }

    fn not_uniform(&self, host_path: &str) -> Result<()> {
        image_check::not_uniform(&self.container_path(host_path))
    }

    fn shot(&self, vm: &str, label: &str) -> Result<String> {
        let dest = self
            .ctx
            .paths
            .out_dir(vm)?
            .join(format!("shot-{}.png", validate_name(label)?));
        Lab::shot(self, vm, Some(&dest)).map(|p| self.host_path(&p))
    }

    fn reboot(&self, vm: &str, timeout: Duration) -> Result<()> {
        self.restart(vm, timeout)
    }

    fn snap(&self, vm: &str, name: &str, timeout: Duration) -> Result<()> {
        self.ctx.stop(vm)?;
        snap::save(&self.ctx, vm, name)?;
        self.ctx.start(vm)?;
        guest::wait_ssh(&self.ctx, vm, timeout)
    }

    fn save_log(&self, vm: &str, name: &str, stdout: &str, stderr: &str) -> Result<String> {
        let dest = self.ctx.paths.out_dir(vm)?.join(format!("{name}.log"));
        ensure_parent(&dest)?;
        let text = format!("--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}\n");
        std::fs::write(&dest, text)
            .map_err(|e| LabError::Env(format!("cannot write {}: {e}", dest.display())))?;
        Ok(self.host_path(&dest))
    }

    fn pause(&self, duration: Duration) {
        sleep(duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::validate_name;

    // verifies: internal — name generation
    #[test]
    fn generated_names_are_valid_and_clean() {
        let name = fresh_name("My Scenario_1", SystemTime::now());
        assert!(validate_name(&name).is_ok(), "{name}");
        assert!(name.starts_with("my-scenario-1-"));
        let long = fresh_name(&"x".repeat(64), SystemTime::now());
        assert!(validate_name(&long).is_ok(), "{long}");
    }
}
