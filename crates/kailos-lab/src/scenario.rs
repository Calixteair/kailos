//! TOML scenarios: options of a new VM, then ordered steps. The engine runs
//! the steps against a [`Bed`], so tests drive it without a VM.
//!
//! ```toml
//! [vm]                      # all optional
//! name = "smoke-1"
//! memory = 2048             # MiB
//! cpus = 2
//! display = true            # false: no display device (`-vga none`)
//!
//! [[step]]
//! name = "boot"             # optional
//! timeout = 180             # seconds, default 60
//! wait = ["true"]           # exactly one action per step
//! report = { key = "boot", value = "ok" }   # set when the step succeeds
//! else = [{ exec = ["true"] }]              # run when the step fails
//! ```
//!
//! Actions: `exec = [argv]` (+ `expect_code`), `wait = [argv]`,
//! `push = { src, dest }` (files and directories), `pull = { src, label }`
//! (guest file to `<label>.png` in the output directory), `key = [keys]`,
//! `type = "text"`, `shot = "label"`, `reboot = true`, `snap = "name"`.
//!
//! Modifiers: `report = { key, value }` or `{ key, stdout = "last_line" }`
//! (`exec` and `wait` only) sets a key of the result; `check = "not_uniform"`
//! (`shot` and `pull` only) fails a screenshot of a single colour; `else` is
//! one level of fallback steps: when the step fails they run in order and
//! the scenario goes on, unless one of them fails too.

use std::collections::BTreeMap;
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
    /// Whether the VM has a display device (default: yes).
    pub display: Option<bool>,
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
    /// Copy a file of the guest to `<label>.png` in the output directory.
    Pull {
        /// Source in the guest.
        src: String,
        /// Name of the copy, without extension.
        label: String,
    },
    /// Take a screenshot with this label.
    Shot(String),
    /// Stop and start the VM again.
    Reboot,
    /// Save a snapshot (the VM restarts).
    Snap(String),
}

/// A check on what a step produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// The screenshot must not be a single colour.
    NotUniform,
}

/// A key of the result set by a successful step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportRule {
    /// A fixed value.
    Value {
        /// Key of the result.
        key: String,
        /// Its value.
        value: String,
    },
    /// The last non-empty line of the standard output, trimmed.
    LastLine {
        /// Key of the result.
        key: String,
    },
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
    /// Check on the screenshot (`shot` and `pull`).
    pub check: Option<Check>,
    /// Result key set when the step succeeds.
    pub report: Option<ReportRule>,
    /// Steps run when this one fails (one level, no nested fallback).
    pub fallback: Vec<Step>,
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
struct RawPull {
    src: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReport {
    key: String,
    value: Option<String>,
    stdout: Option<String>,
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
    pull: Option<RawPull>,
    check: Option<String>,
    report: Option<RawReport>,
    #[serde(rename = "else")]
    fallback: Option<Vec<RawStep>>,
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
        if let Some(p) = self.pull.take() {
            if p.src.is_empty() {
                return Err(bad("`pull` needs a source"));
            }
            found.push(Action::Pull {
                src: p.src,
                label: validate_name(&p.label)?.to_string(),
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

    /// `label` is the name of a step that names nothing; `nested` is true
    /// for a fallback step, which cannot have fallbacks.
    fn into_step(mut self, label: String, nested: bool) -> Result<Step> {
        let label = self.name.clone().unwrap_or(label);
        let wrap = |e: LabError| bad(format!("{label}: {e}"));
        let mut actions = self.actions().map_err(wrap)?;
        if actions.len() != 1 {
            return Err(bad(format!(
                "{label}: exactly one action per step, found {}",
                actions.len()
            )));
        }
        let action = actions.remove(0);
        if self.expect_code.is_some() && !matches!(action, Action::Exec { .. }) {
            return Err(bad(format!("{label}: `expect_code` goes with `exec`")));
        }
        let timeout = self.timeout.unwrap_or(DEFAULT_TIMEOUT_SECS);
        if timeout == 0 {
            return Err(bad(format!("{label}: `timeout` must be at least 1")));
        }
        let check = parse_check(self.check.take(), &action).map_err(wrap)?;
        let report = parse_report(self.report.take(), &action).map_err(wrap)?;
        let fallback = self.fallbacks(&label, nested)?;
        Ok(Step {
            name: label,
            timeout: Duration::from_secs(timeout),
            action,
            check,
            report,
            fallback,
        })
    }

    fn fallbacks(&mut self, label: &str, nested: bool) -> Result<Vec<Step>> {
        let Some(list) = self.fallback.take() else {
            return Ok(Vec::new());
        };
        if nested {
            return Err(bad(format!(
                "{label}: a fallback step cannot have its own `else`"
            )));
        }
        if list.is_empty() {
            return Err(bad(format!("{label}: `else` needs at least one step")));
        }
        list.into_iter()
            .enumerate()
            .map(|(i, step)| step.into_step(format!("{label} / else {}", i + 1), true))
            .collect()
    }
}

fn parse_check(check: Option<String>, action: &Action) -> Result<Option<Check>> {
    let Some(check) = check else {
        return Ok(None);
    };
    if check != "not_uniform" {
        return Err(bad(format!("unknown `check` `{check}`")));
    }
    if matches!(action, Action::Shot(_) | Action::Pull { .. }) {
        Ok(Some(Check::NotUniform))
    } else {
        Err(bad("`check` goes with `shot` or `pull`"))
    }
}

fn parse_report(raw: Option<RawReport>, action: &Action) -> Result<Option<ReportRule>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    if raw.key.is_empty() {
        return Err(bad("`report` needs a key"));
    }
    match (raw.value, raw.stdout.as_deref()) {
        (Some(value), None) => Ok(Some(ReportRule::Value {
            key: raw.key,
            value,
        })),
        (None, Some("last_line")) => {
            if matches!(action, Action::Exec { .. } | Action::Wait { .. }) {
                Ok(Some(ReportRule::LastLine { key: raw.key }))
            } else {
                Err(bad("`report` with `stdout` goes with `exec` or `wait`"))
            }
        }
        (None, Some(other)) => Err(bad(format!("unknown `report` stdout `{other}`"))),
        _ => Err(bad("`report` needs exactly one of `value` and `stdout`")),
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
            .map(|(i, step)| step.into_step(format!("step {}", i + 1), false))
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
    /// Copy a guest file to `<label>.png` in the output directory, giving up
    /// after `timeout`; returns the host path.
    fn pull(&self, vm: &str, src: &str, label: &str, timeout: Duration) -> Result<String>;
    /// Fail when the PNG at this host path is a single colour.
    fn not_uniform(&self, host_path: &str) -> Result<()>;
    /// Take a screenshot; returns the host path.
    fn shot(&self, vm: &str, label: &str) -> Result<String>;
    /// Stop and start the VM, waiting for SSH at most `timeout`.
    fn reboot(&self, vm: &str, timeout: Duration) -> Result<()>;
    /// Save a snapshot and start the VM again, waiting at most `timeout`.
    fn snap(&self, vm: &str, name: &str, timeout: Duration) -> Result<()>;
    /// Save the guest output of a failed step as `<name>.log` in the output
    /// directory of the VM; returns the host path.
    fn save_log(&self, vm: &str, name: &str, stdout: &str, stderr: &str) -> Result<String>;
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
    /// The step failed and its fallback steps made up for it.
    pub recovered: bool,
    /// Why the step failed, for a recovered step.
    pub error: Option<String>,
    /// This is a fallback step of the previous recovered step.
    pub fallback: bool,
}

/// What a scenario run produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunOutcome {
    /// Steps that went through, in order; the fallback steps of a recovered
    /// step follow it, marked `fallback`.
    pub steps: Vec<StepResult>,
    /// Keys set by successful steps; a later step overwrites a key.
    pub report: BTreeMap<String, String>,
}

/// What a step produced.
#[derive(Default)]
struct Ran {
    output: Option<String>,
    stdout: Option<String>,
}

/// Why a step failed, and the guest output (stdout, stderr) of the last
/// attempt when there was one.
struct Failure {
    detail: String,
    output: Option<(String, String)>,
    log: Option<String>,
}

impl Failure {
    fn new(detail: impl std::fmt::Display) -> Self {
        Self {
            detail: detail.to_string(),
            output: None,
            log: None,
        }
    }

    fn with_output(detail: String, out: &GuestOutput) -> Self {
        Self {
            output: Some((out.stdout.clone(), out.stderr.clone())),
            ..Self::new(detail)
        }
    }
}

/// Run `steps` in order. A failed step runs its fallback steps, if any, and
/// the scenario goes on; the first failure without a way out stops it and
/// names its step (a failing fallback step names itself).
///
/// The full guest output of a failed `exec` or `wait` step is saved as
/// `step-<n>.log` (`n` is the 1-based position of the step; a fallback step
/// is `step-<n>-else-<m>.log`); the detail of the failure names the file.
pub fn run_steps(bed: &dyn Bed, vm: &str, steps: &[Step]) -> Result<RunOutcome> {
    let mut run = RunOutcome::default();
    for (index, step) in steps.iter().enumerate() {
        let n = index + 1;
        let failed = |step: &Step, f: Failure| LabError::StepFailed {
            step: step.name.clone(),
            detail: f.detail,
            log: f.log,
        };
        match attempt(bed, vm, step, &format!("step-{n}"), &mut run.report) {
            Ok(output) => run.steps.push(result(step, output, None, false)),
            Err(f) if step.fallback.is_empty() => return Err(failed(step, f)),
            Err(f) => {
                run.steps.push(result(step, None, Some(f.detail), false));
                for (m, fallback) in step.fallback.iter().enumerate() {
                    let log = format!("step-{n}-else-{}", m + 1);
                    let output = attempt(bed, vm, fallback, &log, &mut run.report)
                        .map_err(|f| failed(fallback, f))?;
                    run.steps.push(result(fallback, output, None, true));
                }
            }
        }
    }
    Ok(run)
}

fn result(
    step: &Step,
    output: Option<String>,
    error: Option<String>,
    fallback: bool,
) -> StepResult {
    StepResult {
        name: step.name.clone(),
        output,
        recovered: error.is_some(),
        error,
        fallback,
    }
}

/// Run one step, check what it produced, then record its report key. The
/// guest output of a failure is saved under the name `log`.
fn attempt(
    bed: &dyn Bed,
    vm: &str,
    step: &Step,
    log: &str,
    report: &mut BTreeMap<String, String>,
) -> std::result::Result<Option<String>, Failure> {
    let ran = run_step(bed, vm, step).map_err(|f| save_output(bed, vm, log, f))?;
    if let (Some(Check::NotUniform), Some(path)) = (step.check, &ran.output) {
        bed.not_uniform(path).map_err(Failure::new)?;
    }
    match &step.report {
        Some(ReportRule::Value { key, value }) => {
            report.insert(key.clone(), value.clone());
        }
        Some(ReportRule::LastLine { key }) => {
            report.insert(
                key.clone(),
                last_line(ran.stdout.as_deref().unwrap_or_default()),
            );
        }
        None => {}
    }
    Ok(ran.output)
}

/// Save the guest output of a failure and name the file in its detail.
fn save_output(bed: &dyn Bed, vm: &str, log: &str, mut failure: Failure) -> Failure {
    let Some((stdout, stderr)) = failure.output.take() else {
        return failure;
    };
    match bed.save_log(vm, log, &stdout, &stderr) {
        Ok(path) => {
            failure.detail = format!("{} (full output: {path})", failure.detail);
            failure.log = Some(path);
        }
        Err(err) => failure.detail = format!("{} (output not saved: {err})", failure.detail),
    }
    failure
}

/// The last non-empty line of `text`, trimmed (empty when there is none).
fn last_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or_default()
        .to_string()
}

/// The last characters of a message, on one line.
fn brief(text: &str) -> String {
    let flat = text.trim().replace('\n', " ");
    let skip = flat.chars().count().saturating_sub(DETAIL_MAX);
    flat.chars().skip(skip).collect()
}

fn run_step(bed: &dyn Bed, vm: &str, step: &Step) -> std::result::Result<Ran, Failure> {
    let timeout = step.timeout;
    let plain = |r: Result<()>| r.map(|()| Ran::default()).map_err(Failure::new);
    let shown = |r: Result<String>| {
        r.map(|path| Ran {
            output: Some(path),
            stdout: None,
        })
        .map_err(Failure::new)
    };
    match &step.action {
        Action::Exec { argv, expect_code } => {
            let out = bed.exec(vm, argv, timeout).map_err(Failure::new)?;
            if out.code == *expect_code {
                return Ok(Ran {
                    output: None,
                    stdout: Some(out.stdout),
                });
            }
            Err(Failure::with_output(
                format!(
                    "exit code {} (expected {expect_code}): {}",
                    out.code,
                    brief(&out.stderr)
                ),
                &out,
            ))
        }
        Action::Wait { argv } => wait(bed, vm, argv, timeout).map(|stdout| Ran {
            output: None,
            stdout: Some(stdout),
        }),
        Action::Push { src, dest } => plain(bed.push(vm, src, dest, timeout)),
        Action::Pull { src, label } => shown(bed.pull(vm, src, label, timeout)),
        Action::Key(keys) => plain(bed.key(vm, keys)),
        Action::Type(text) => plain(bed.type_text(vm, text)),
        Action::Shot(label) => shown(bed.shot(vm, label)),
        Action::Reboot => plain(bed.reboot(vm, timeout)),
        Action::Snap(name) => plain(bed.snap(vm, name, timeout)),
    }
}

/// Retry `argv` until it exits 0 or `timeout` passes; returns its last stdout.
fn wait(
    bed: &dyn Bed,
    vm: &str,
    argv: &[String],
    timeout: Duration,
) -> std::result::Result<String, Failure> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let (last, output) = match bed.exec(vm, argv, remaining.max(Duration::from_secs(1))) {
            Ok(out) if out.code == 0 => return Ok(out.stdout),
            Ok(out) => (
                format!("exit code {}: {}", out.code, brief(&out.stderr)),
                Some(out),
            ),
            Err(err) => (err.to_string(), None),
        };
        if Instant::now() >= deadline {
            let detail = format!("timed out after {}s: {last}", timeout.as_secs());
            return Err(match output {
                Some(out) => Failure::with_output(detail, &out),
                None => Failure::new(detail),
            });
        }
        bed.pause(WAIT_POLL);
    }
}
