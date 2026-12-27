//! TOML scenarios: options of a new VM, then ordered steps. The engine runs
//! the steps against a [`Bed`], so tests drive it without a VM.
//!
//! ```toml
//! [vm]                      # all optional
//! name = "smoke-1"
//! memory = 2048             # MiB
//! cpus = 2
//!
//! [[step]]
//! name = "boot"             # optional
//! timeout = 180             # seconds, default 60
//! wait = ["true"]           # exactly one action per step
//! ```
//!
//! Actions: `exec = [argv]` (+ `expect_code`), `wait = [argv]`,
//! `push = { src, dest }`, `key = [keys]`, `type = "text"`, `shot = "label"`,
//! `reboot = true`, `snap = "name"`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::error::{LabError, Result};
use crate::guest::GuestOutput;
use crate::paths::validate_name;

/// Seconds a step may take when it names no timeout.
pub const DEFAULT_TIMEOUT_SECS: u64 = 60;
const WAIT_POLL: Duration = Duration::from_secs(1);
const DETAIL_MAX: usize = 300;

/// Options of the VM a scenario runs on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VmOptions {
    /// VM name (default: the scenario name and a random suffix).
    pub name: Option<String>,
    /// Memory in MiB.
    pub memory: Option<u32>,
    /// Number of CPUs.
    pub cpus: Option<u32>,
}

/// What a step does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Run a command, expecting an exit code.
    Exec {
        /// Command and arguments.
        argv: Vec<String>,
        /// Exit code that counts as success.
        expect_code: i32,
    },
    /// Retry a command until it succeeds or the step times out.
    Wait {
        /// Command and arguments.
        argv: Vec<String>,
    },
    /// Copy a file of the repository into the guest.
    Push {
        /// Source (relative: from the repository).
        src: PathBuf,
        /// Destination in the guest.
        dest: String,
    },
    /// Press one key chord.
    Key(Vec<String>),
    /// Type a text.
    Type(String),
    /// Take a screenshot with this label.
    Shot(String),
    /// Stop and start the VM again.
    Reboot,
    /// Save a snapshot (the VM restarts).
    Snap(String),
}

/// One ordered step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Name shown in reports.
    pub name: String,
    /// Longest the step may take.
    pub timeout: Duration,
    /// What it does.
    pub action: Action,
}

/// A parsed scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scenario {
    /// Scenario name (file stem).
    pub name: String,
    /// Options of its VM.
    pub vm: VmOptions,
    /// Steps in order.
    pub steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawScenario {
    #[serde(default)]
    vm: VmOptions,
    #[serde(default)]
    step: Vec<RawStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPush {
    src: PathBuf,
    dest: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    name: Option<String>,
    timeout: Option<u64>,
    expect_code: Option<i32>,
    exec: Option<Vec<String>>,
    wait: Option<Vec<String>>,
    push: Option<RawPush>,
    key: Option<Vec<String>>,
    #[serde(rename = "type")]
    type_text: Option<String>,
    shot: Option<String>,
    reboot: Option<bool>,
    snap: Option<String>,
}

fn bad(msg: impl std::fmt::Display) -> LabError {
    LabError::Usage(format!("invalid scenario: {msg}"))
}

fn argv(value: Vec<String>, what: &str) -> Result<Vec<String>> {
    if value.is_empty() {
        Err(bad(format!("`{what}` needs a command")))
    } else {
        Ok(value)
    }
}

impl RawStep {
    fn actions(&mut self) -> Result<Vec<Action>> {
        let mut found = Vec::new();
        if let Some(v) = self.exec.take() {
            let expect_code = self.expect_code.unwrap_or(0);
            found.push(Action::Exec {
                argv: argv(v, "exec")?,
                expect_code,
            });
        }
        if let Some(v) = self.wait.take() {
            found.push(Action::Wait {
                argv: argv(v, "wait")?,
            });
        }
        if let Some(p) = self.push.take() {
            found.push(Action::Push {
                src: p.src,
                dest: p.dest,
            });
        }
        if let Some(v) = self.key.take() {
            found.push(Action::Key(argv(v, "key")?));
        }
        found.extend(self.type_text.take().map(Action::Type));
        if let Some(label) = self.shot.take() {
            found.push(Action::Shot(validate_name(&label)?.to_string()));
        }
        match self.reboot.take() {
            Some(true) => found.push(Action::Reboot),
            Some(false) => return Err(bad("`reboot` can only be true")),
            None => {}
        }
        if let Some(name) = self.snap.take() {
            found.push(Action::Snap(validate_name(&name)?.to_string()));
        }
        Ok(found)
    }

    fn into_step(mut self, index: usize) -> Result<Step> {
        let label = self.name.clone().unwrap_or_else(|| format!("step {index}"));
        let wrap = |e: LabError| bad(format!("{label}: {e}"));
        let mut actions = self.actions().map_err(wrap)?;
        if actions.len() != 1 {
            return Err(bad(format!(
                "{label}: exactly one action per step, found {}",
                actions.len()
            )));
        }
        if self.expect_code.is_some() && !matches!(actions[0], Action::Exec { .. }) {
            return Err(bad(format!("{label}: `expect_code` goes with `exec`")));
        }
        let timeout = self.timeout.unwrap_or(DEFAULT_TIMEOUT_SECS);
        if timeout == 0 {
            return Err(bad(format!("{label}: `timeout` must be at least 1")));
        }
        Ok(Step {
            name: label,
            timeout: Duration::from_secs(timeout),
            action: actions.remove(0),
        })
    }
}

impl Scenario {
    /// Parse a scenario text; `name` names the scenario.
    pub fn parse(name: &str, text: &str) -> Result<Self> {
        let raw: RawScenario = toml::from_str(text).map_err(bad)?;
        if let Some(vm_name) = &raw.vm.name {
            validate_name(vm_name)?;
        }
        if raw.step.is_empty() {
            return Err(bad("no `[[step]]`"));
        }
        let steps = raw
            .step
            .into_iter()
            .enumerate()
            .map(|(i, step)| step.into_step(i + 1))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            name: name.to_string(),
            vm: raw.vm,
            steps,
        })
    }
}

/// Load a scenario file.
pub fn load(path: &Path) -> Result<Scenario> {
    let text = std::fs::read_to_string(path).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => LabError::NotFound(format!("scenario {}", path.display())),
        _ => LabError::Env(format!("cannot read {}: {err}", path.display())),
    })?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("run");
    Scenario::parse(stem, &text)
}

/// What a scenario needs from a running VM. [`crate::lab::Lab`] is the real
/// one; tests use a recording fake.
pub trait Bed {
    /// Run a command in the guest, killed after `timeout`.
    fn exec(&self, vm: &str, argv: &[String], timeout: Duration) -> Result<GuestOutput>;
    /// Copy a file into the guest, giving up after `timeout`.
    fn push(&self, vm: &str, src: &Path, dest: &str, timeout: Duration) -> Result<()>;
    /// Press one key chord.
    fn key(&self, vm: &str, keys: &[String]) -> Result<()>;
    /// Type a text.
    fn type_text(&self, vm: &str, text: &str) -> Result<()>;
    /// Take a screenshot; returns the host path.
    fn shot(&self, vm: &str, label: &str) -> Result<String>;
    /// Stop and start the VM, waiting for SSH at most `timeout`.
    fn reboot(&self, vm: &str, timeout: Duration) -> Result<()>;
    /// Save a snapshot and start the VM again, waiting at most `timeout`.
    fn snap(&self, vm: &str, name: &str, timeout: Duration) -> Result<()>;
    /// Sleep between two attempts of a `wait` step.
    fn pause(&self, duration: Duration);
}

/// A step that went through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepResult {
    /// Step name.
    pub name: String,
    /// What it produced (a screenshot path), if anything.
    pub output: Option<String>,
}

/// Run `steps` in order and stop at the first failure, which names its step.
/// (Fallback steps, SPEC-0006, will extend [`Action`] and this loop.)
pub fn run_steps(bed: &dyn Bed, vm: &str, steps: &[Step]) -> Result<Vec<StepResult>> {
    let mut done = Vec::new();
    for step in steps {
        match run_step(bed, vm, step) {
            Ok(output) => done.push(StepResult {
                name: step.name.clone(),
                output,
            }),
            Err(detail) => {
                return Err(LabError::StepFailed {
                    step: step.name.clone(),
                    detail,
                });
            }
        }
    }
    Ok(done)
}

/// The last characters of a message, on one line.
fn brief(text: &str) -> String {
    let flat = text.trim().replace('\n', " ");
    let skip = flat.chars().count().saturating_sub(DETAIL_MAX);
    flat.chars().skip(skip).collect()
}

fn run_step(bed: &dyn Bed, vm: &str, step: &Step) -> std::result::Result<Option<String>, String> {
    let timeout = step.timeout;
    let failed = |e: LabError| e.to_string();
    match &step.action {
        Action::Exec { argv, expect_code } => {
            let out = bed.exec(vm, argv, timeout).map_err(failed)?;
            if out.code == *expect_code {
                return Ok(None);
            }
            Err(format!(
                "exit code {} (expected {expect_code}): {}",
                out.code,
                brief(&out.stderr)
            ))
        }
        Action::Wait { argv } => wait(bed, vm, argv, timeout).map(|()| None),
        Action::Push { src, dest } => bed
            .push(vm, src, dest, timeout)
            .map(|()| None)
            .map_err(failed),
        Action::Key(keys) => bed.key(vm, keys).map(|()| None).map_err(failed),
        Action::Type(text) => bed.type_text(vm, text).map(|()| None).map_err(failed),
        Action::Shot(label) => bed.shot(vm, label).map(Some).map_err(failed),
        Action::Reboot => bed.reboot(vm, timeout).map(|()| None).map_err(failed),
        Action::Snap(name) => bed.snap(vm, name, timeout).map(|()| None).map_err(failed),
    }
}

/// Retry `argv` until it exits 0 or `timeout` passes.
fn wait(
    bed: &dyn Bed,
    vm: &str,
    argv: &[String],
    timeout: Duration,
) -> std::result::Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let last = match bed.exec(vm, argv, remaining.max(Duration::from_secs(1))) {
            Ok(out) if out.code == 0 => return Ok(()),
            Ok(out) => format!("exit code {}: {}", out.code, brief(&out.stderr)),
            Err(err) => err.to_string(),
        };
        if Instant::now() >= deadline {
            return Err(format!("timed out after {}s: {last}", timeout.as_secs()));
        }
        bed.pause(WAIT_POLL);
    }
}
