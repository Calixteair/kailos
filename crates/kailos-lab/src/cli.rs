//! Command line: hand-written parsing, one [`Report`] per command.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::config::LabConfig;
use crate::error::{LabError, Result};
use crate::exec::{SystemClock, SystemRunner};
use crate::guest;
use crate::image;
use crate::lab::{Lab, NewOptions, SSH_WAIT_NEW};
use crate::paths::{Paths, REPO};
use crate::report::{Report, Source};
use crate::scenario;
use crate::snap;
use crate::vm::Ctx;
use crate::vm::procs::ProcTable;

/// Text of `--help`.
pub const USAGE: &str = "\
usage: kailos-lab [--json] <command>

  image update | ls               refresh or list the images
  new [--name N] [--memory MB] [--cpus N]
                                  create and start a VM
  ls                              list the VMs
  start|stop|rm <vm>              life cycle
  exec <vm> -- <cmd> [args...]    run a command in the guest (exits with its code)
  shot <vm> [path]                screenshot (PNG); a relative path is under out/lab/
  key <vm> <keys...>              press one chord, e.g. ctrl-alt-f2
  type <vm> <text>                type a text
  push <vm> <src> <dest>          copy a file or directory of the repository into the guest
  snap save|restore <vm> <name>   snapshots (the VM must be stopped)
  snap ls <vm>
  run <scenario> [--keep] [--no-display]
                                  run a scenario (file or name in lab/scenarios);
                                  --no-display starts the VM without a display device
  smoke [--keep] [--no-display]   run lab/scenarios/smoke.toml
  logs <vm>                       serial log of the VM

  --json      print one JSON object instead of text
  --version   print the version
exit codes: 0 ok, 1 failed step, 125 lab or environment error, 126 usage, 127 unknown VM,
snapshot or scenario; `exec` exits with the guest command's code";

/// Longest a `push` may take.
const PUSH_TIMEOUT: Duration = Duration::from_secs(300);
const SMOKE: &str = "lab/scenarios/smoke.toml";
const SCENARIOS_DIR: &str = "lab/scenarios";

/// What the program prints and exits with.
#[derive(Debug)]
pub struct Outcome {
    /// Result of the command.
    pub report: Report,
    /// Whether `--json` was given.
    pub json: bool,
}

impl Outcome {
    /// Process exit code.
    pub fn exit_code(&self) -> u8 {
        u8::try_from(self.report.exit_code).unwrap_or(125)
    }

    /// Print the result: JSON on stdout with `--json`; else short text, with
    /// errors on stderr and the guest's own output for `exec`.
    pub fn emit(&self) {
        let report = &self.report;
        if self.json {
            println!("{}", report.render(true));
        } else if report.source == Source::Guest {
            write_raw(&report.data["stdout"], false);
            write_raw(&report.data["stderr"], true);
        } else if matches!(report.command.as_str(), "help" | "version") {
            println!("{}", report.data["text"].as_str().unwrap_or_default());
        } else if let Some(err) = &report.error {
            eprintln!("kailos-lab: {}: {err}", report.command);
            human_lines(&report.data)
                .iter()
                .for_each(|l| eprintln!("{l}"));
        } else {
            println!("{}: ok", report.command);
            human_lines(&report.data)
                .iter()
                .for_each(|l| println!("{l}"));
        }
    }
}

fn write_raw(value: &Value, to_stderr: bool) {
    let text = value.as_str().unwrap_or_default().as_bytes();
    // A closed pipe is the reader's choice, not an error of the lab.
    let _ = if to_stderr {
        std::io::stderr().write_all(text)
    } else {
        std::io::stdout().write_all(text)
    };
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        _ => None,
    }
}

fn describe(item: &Value) -> String {
    match item {
        Value::Object(map) => map
            .iter()
            .filter_map(|(k, v)| scalar(v).map(|s| format!("{k}={s}")))
            .collect::<Vec<_>>()
            .join(" "),
        other => scalar(other).unwrap_or_default(),
    }
}

/// `key: value` lines of a report payload; lists get one indented line per item.
fn human_lines(data: &Value) -> Vec<String> {
    let Value::Object(map) = data else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    let (objects, others): (Vec<_>, Vec<_>) = map.iter().partition(|(_, v)| v.is_object());
    for (key, value) in others {
        match value {
            Value::Array(items) if items.is_empty() => lines.push(format!("{key}: none")),
            Value::Array(items) => {
                lines.push(format!("{key}:"));
                lines.extend(items.iter().map(|i| format!("  {}", describe(i))));
            }
            other => lines.extend(scalar(other).map(|s| format!("{key}: {s}"))),
        }
    }
    // Objects (the `report` of a scenario) come last, one `key: value` per entry.
    for (_, value) in objects {
        if let Value::Object(entries) = value {
            let mut entries: Vec<_> = entries.iter().collect();
            entries.sort_by_key(|(k, _)| k.as_str());
            lines.extend(
                entries
                    .iter()
                    .filter_map(|(k, v)| scalar(v).map(|s| format!("{k}: {s}"))),
            );
        }
    }
    lines
}

/// A parsed command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// `--help`.
    Help,
    /// `--version`.
    Version,
    /// `image update`.
    ImageUpdate,
    /// `image ls`.
    ImageLs,
    /// `new`.
    New(NewOptions),
    /// `ls`.
    Ls,
    /// `start <vm>`.
    Start(String),
    /// `stop <vm>`.
    Stop(String),
    /// `rm <vm>`.
    Rm(String),
    /// `exec <vm> -- <cmd...>`.
    Exec(String, Vec<String>),
    /// `shot <vm> [path]`.
    Shot(String, Option<PathBuf>),
    /// `key <vm> <keys...>`.
    Key(String, Vec<String>),
    /// `type <vm> <text>`.
    Type(String, String),
    /// `push <vm> <src> <dest>`.
    Push(String, PathBuf, String),
    /// `snap save <vm> <name>`.
    SnapSave(String, String),
    /// `snap restore <vm> <name>`.
    SnapRestore(String, String),
    /// `snap ls <vm>`.
    SnapLs(String),
    /// `run <scenario> [--keep] [--no-display]` and `smoke [...]`.
    Run {
        /// Report name (`run` or `smoke`).
        command: &'static str,
        /// Scenario file or name.
        scenario: String,
        /// Keep the VM afterwards.
        keep: bool,
        /// Start the VM without a display device.
        no_display: bool,
    },
    /// `logs <vm>`.
    Logs(String),
}

impl Command {
    /// Name used in the report.
    fn name(&self) -> &'static str {
        match self {
            Self::Help => "help",
            Self::Version => "version",
            Self::ImageUpdate => "image-update",
            Self::ImageLs => "image-ls",
            Self::New(_) => "new",
            Self::Ls => "ls",
            Self::Start(_) => "start",
            Self::Stop(_) => "stop",
            Self::Rm(_) => "rm",
            Self::Exec(..) => "exec",
            Self::Shot(..) => "shot",
            Self::Key(..) => "key",
            Self::Type(..) => "type",
            Self::Push(..) => "push",
            Self::SnapSave(..) => "snap-save",
            Self::SnapRestore(..) => "snap-restore",
            Self::SnapLs(_) => "snap-ls",
            Self::Run { command, .. } => command,
            Self::Logs(_) => "logs",
        }
    }
}

fn usage(msg: impl std::fmt::Display) -> LabError {
    LabError::Usage(format!("{msg} (see `kailos-lab --help`)"))
}

/// Drop the first `--` and refuse other `--options` before it; what follows
/// the marker is kept verbatim.
fn clean(args: Vec<String>) -> Result<Vec<String>> {
    let Some(marker) = args.iter().position(|a| a == "--") else {
        if let Some(opt) = args.iter().find(|a| a.starts_with("--")) {
            return Err(usage(format!("unknown option `{opt}`")));
        }
        return Ok(args);
    };
    if let Some(opt) = args[..marker].iter().find(|a| a.starts_with("--")) {
        return Err(usage(format!("unknown option `{opt}`")));
    }
    let mut args = args;
    args.remove(marker);
    Ok(args)
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != flag);
    args.len() != before
}

fn take_value(args: &mut Vec<String>, flag: &str) -> Result<Option<String>> {
    let Some(at) = args.iter().position(|a| a == flag) else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(usage(format!("`{flag}` needs a value")));
    }
    let value = args.remove(at + 1);
    args.remove(at);
    Ok(Some(value))
}

fn take_number(args: &mut Vec<String>, flag: &str) -> Result<Option<u32>> {
    take_value(args, flag)?
        .map(|v| {
            v.parse::<u32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| usage(format!("`{flag}` needs a positive number, got `{v}`")))
        })
        .transpose()
}

/// Exactly `N` arguments.
fn exactly<const N: usize>(command: &str, args: Vec<String>) -> Result<[String; N]> {
    let args = clean(args)?;
    let got = args.len();
    args.try_into()
        .map_err(|_| usage(format!("{command}: expects {N} argument(s), got {got}")))
}

/// The VM name and the arguments after it (at least `min` of them).
fn vm_and_rest(command: &str, args: Vec<String>, min: usize) -> Result<(String, Vec<String>)> {
    let mut args = clean(args)?;
    if args.len() < 1 + min {
        return Err(usage(format!("{command}: missing argument")));
    }
    let vm = args.remove(0);
    Ok((vm, args))
}

fn parse_new(mut args: Vec<String>) -> Result<Command> {
    let name = take_value(&mut args, "--name")?;
    let memory_mb = take_number(&mut args, "--memory")?;
    let cpus = take_number(&mut args, "--cpus")?;
    exactly::<0>("new", args)?;
    Ok(Command::New(NewOptions {
        name,
        memory_mb,
        cpus,
        display: None,
    }))
}

fn parse_run(command: &'static str, mut args: Vec<String>) -> Result<Command> {
    let keep = take_flag(&mut args, "--keep");
    let no_display = take_flag(&mut args, "--no-display");
    let scenario = if command == "smoke" {
        exactly::<0>(command, args)?;
        SMOKE.to_string()
    } else {
        let [scenario] = exactly::<1>(command, args)?;
        scenario
    };
    Ok(Command::Run {
        command,
        scenario,
        keep,
        no_display,
    })
}

fn parse_image(args: Vec<String>) -> Result<Command> {
    match args.first().map(String::as_str) {
        Some("update") => {
            exactly::<0>("image update", args[1..].to_vec()).map(|_| Command::ImageUpdate)
        }
        Some("ls") => exactly::<0>("image ls", args[1..].to_vec()).map(|_| Command::ImageLs),
        _ => Err(usage("image: expects `update` or `ls`")),
    }
}

fn parse_snap(mut args: Vec<String>) -> Result<Command> {
    if args.is_empty() {
        return Err(usage("snap: expects `save`, `restore` or `ls`"));
    }
    let sub = args.remove(0);
    match sub.as_str() {
        "save" => exactly::<2>("snap save", args).map(|[v, n]| Command::SnapSave(v, n)),
        "restore" => exactly::<2>("snap restore", args).map(|[v, n]| Command::SnapRestore(v, n)),
        "ls" => exactly::<1>("snap ls", args).map(|[v]| Command::SnapLs(v)),
        other => Err(usage(format!("snap: unknown subcommand `{other}`"))),
    }
}

/// Commands that start with a VM name.
fn parse_vm_command(word: &str, args: Vec<String>) -> Result<Command> {
    match word {
        "start" => exactly::<1>(word, args).map(|[v]| Command::Start(v)),
        "stop" => exactly::<1>(word, args).map(|[v]| Command::Stop(v)),
        "rm" => exactly::<1>(word, args).map(|[v]| Command::Rm(v)),
        "logs" => exactly::<1>(word, args).map(|[v]| Command::Logs(v)),
        "type" => exactly::<2>(word, args).map(|[v, text]| Command::Type(v, text)),
        "push" => exactly::<3>(word, args).map(|[v, src, dest]| Command::Push(v, src.into(), dest)),
        "exec" => vm_and_rest(word, args, 1).map(|(v, argv)| Command::Exec(v, argv)),
        "key" => vm_and_rest(word, args, 1).map(|(v, keys)| Command::Key(v, keys)),
        "shot" => parse_shot(args),
        other => Err(usage(format!("unknown command `{other}`"))),
    }
}

fn parse_shot(args: Vec<String>) -> Result<Command> {
    let (vm, mut rest) = vm_and_rest("shot", args, 0)?;
    match rest.len() {
        0 => Ok(Command::Shot(vm, None)),
        1 => Ok(Command::Shot(vm, Some(rest.remove(0).into()))),
        _ => Err(usage("shot: expects `<vm> [path]`")),
    }
}

/// Parse a command line without `--json`.
pub fn parse(mut args: Vec<String>) -> Result<Command> {
    if args.is_empty() {
        return Err(usage("no command given"));
    }
    let word = args.remove(0);
    match word.as_str() {
        "--help" | "-h" | "help" => Ok(Command::Help),
        "--version" | "-V" => Ok(Command::Version),
        "image" => parse_image(args),
        "snap" => parse_snap(args),
        "new" => parse_new(args),
        "ls" => exactly::<0>("ls", args).map(|_| Command::Ls),
        "run" => parse_run("run", args),
        "smoke" => parse_run("smoke", args),
        other => parse_vm_command(other, args),
    }
}

/// Remove `--json` (only before a `--` marker); true when it was there.
fn split_json(args: &[String]) -> (bool, Vec<String>) {
    let marker = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let json = args[..marker].iter().any(|a| a == "--json");
    let rest = args
        .iter()
        .enumerate()
        .filter(|(i, a)| *i >= marker || *a != "--json")
        .map(|(_, a)| a.clone())
        .collect();
    (json, rest)
}

/// Parse and run a command line (without the program name).
pub fn run(args: &[String]) -> Outcome {
    let (json, rest) = split_json(args);
    let name = rest
        .first()
        .map_or("kailos-lab", String::as_str)
        .to_string();
    let report = match parse(rest) {
        Ok(command) => {
            execute(&command).unwrap_or_else(|err| Report::failure(command.name(), &err))
        }
        Err(err) => Report::failure(&name, &err),
    };
    Outcome { report, json }
}

fn ok(command: &str, data: Value) -> Result<Report> {
    Ok(Report::success(command, data))
}

fn execute(command: &Command) -> Result<Report> {
    match command {
        Command::Help => ok("help", json!({ "text": USAGE })),
        Command::Version => ok(
            "version",
            json!({ "text": format!("kailos-lab {}", env!("CARGO_PKG_VERSION")) }),
        ),
        other => with_lab(|lab| dispatch(lab, other)),
    }
}

/// Build the real collaborators and run `f` with them.
fn with_lab<T>(f: impl FnOnce(&Lab) -> Result<T>) -> Result<T> {
    let paths = Paths::from_env();
    let cfg = LabConfig::load(&Path::new(REPO).join("lab/lab.toml"))?;
    let (runner, clock, procs) = (SystemRunner, SystemClock, ProcTable::default());
    let lab = Lab {
        ctx: Ctx::new(&paths, &runner, &procs),
        cfg: &cfg,
        clock: &clock,
    };
    f(&lab)
}

fn dispatch(lab: &Lab, command: &Command) -> Result<Report> {
    let name = command.name();
    match command {
        Command::ImageUpdate => cmd_image_update(lab),
        Command::ImageLs => cmd_image_ls(),
        Command::New(opts) => cmd_new(lab, opts),
        Command::Ls => cmd_ls(lab),
        Command::Start(vm) => cmd_start(lab, vm),
        Command::Stop(vm) => lab
            .ctx
            .stop(vm)
            .and_then(|()| ok(name, json!({ "vm": vm }))),
        Command::Rm(vm) => cmd_rm(lab, vm),
        Command::Exec(vm, argv) => cmd_exec(lab, vm, argv),
        Command::Shot(vm, path) => cmd_shot(lab, vm, path.as_deref()),
        Command::Key(vm, keys) => lab
            .key(vm, keys)
            .and_then(|()| ok(name, json!({ "vm": vm }))),
        Command::Type(vm, text) => lab
            .type_text(vm, text)
            .and_then(|()| ok(name, json!({ "vm": vm }))),
        Command::Push(vm, src, dest) => guest::push(&lab.ctx, vm, src, dest, PUSH_TIMEOUT)
            .and_then(|()| ok(name, json!({ "vm": vm, "dest": dest }))),
        Command::SnapSave(vm, snapshot) => snap::save(&lab.ctx, vm, snapshot)
            .and_then(|()| ok(name, json!({ "vm": vm, "snapshot": snapshot }))),
        Command::SnapRestore(vm, snapshot) => snap::restore(&lab.ctx, vm, snapshot)
            .and_then(|()| ok(name, json!({ "vm": vm, "snapshot": snapshot }))),
        Command::SnapLs(vm) => snap::list(&lab.ctx, vm)
            .and_then(|snapshots| ok(name, json!({ "vm": vm, "snapshots": snapshots }))),
        Command::Run {
            command,
            scenario,
            keep,
            no_display,
        } => cmd_run(lab, command, scenario, (*keep, *no_display)),
        Command::Logs(vm) => cmd_logs(lab, vm),
        Command::Help | Command::Version => Err(usage("internal: help is not a lab command")),
    }
}

fn cmd_image_update(lab: &Lab) -> Result<Report> {
    let path = lab.update_image()?;
    ok(
        "image-update",
        json!({ "path": path.display().to_string() }),
    )
}

fn cmd_image_ls() -> Result<Report> {
    let images: Vec<Value> = image::list()?
        .into_iter()
        .map(|i| json!({ "date": i.date, "version": i.version, "kind": i.kind, "path": i.path.display().to_string() }))
        .collect();
    ok("image-ls", json!({ "images": images }))
}

fn cmd_new(lab: &Lab, opts: &NewOptions) -> Result<Report> {
    let vm = lab.new_vm(opts)?;
    if let Err(err) = guest::wait_ssh(&lab.ctx, &vm.name, SSH_WAIT_NEW) {
        return Err(match lab.ctx.rm(&vm.name) {
            Ok(_) => LabError::Env(format!("{err}; the VM `{}` was removed", vm.name)),
            Err(rm) => LabError::Env(format!(
                "{err}; the VM `{}` could not be removed either: {rm}",
                vm.name
            )),
        });
    }
    ok("new", json!({ "vm": vm.name, "ssh_port": vm.ssh_port }))
}

fn cmd_ls(lab: &Lab) -> Result<Report> {
    let listing = lab.ctx.list()?;
    let vms: Vec<Value> = listing
        .vms
        .iter()
        .map(|v| json!({ "name": v.name, "running": v.running, "ssh_port": v.ssh_port }))
        .collect();
    ok(
        "ls",
        json!({ "vms": vms, "orphans_removed": listing.orphans_removed }),
    )
}

fn cmd_start(lab: &Lab, vm: &str) -> Result<Report> {
    lab.ctx.start(vm)?;
    guest::wait_ssh(&lab.ctx, vm, SSH_WAIT_NEW)?;
    ok("start", json!({ "vm": vm }))
}

fn cmd_rm(lab: &Lab, vm: &str) -> Result<Report> {
    let orphans = lab.ctx.rm(vm)?;
    ok("rm", json!({ "vm": vm, "orphans_removed": orphans }))
}

fn cmd_exec(lab: &Lab, vm: &str, argv: &[String]) -> Result<Report> {
    let out = lab.exec(vm, argv)?;
    Ok(Report {
        command: "exec".into(),
        ok: out.code == 0,
        source: Source::Guest,
        exit_code: out.code,
        data: json!({ "stdout": out.stdout, "stderr": out.stderr }),
        error: (out.code != 0).then(|| format!("command exited with code {}", out.code)),
    })
}

fn cmd_shot(lab: &Lab, vm: &str, path: Option<&Path>) -> Result<Report> {
    let saved = lab.shot(vm, path)?;
    ok("shot", json!({ "vm": vm, "path": lab.host_path(&saved) }))
}

fn cmd_logs(lab: &Lab, vm: &str) -> Result<Report> {
    let (saved, tail) = lab.logs(vm)?;
    ok(
        "logs",
        json!({ "vm": vm, "serial_log": lab.host_path(&saved), "tail": tail }),
    )
}

/// A scenario argument: an existing file, a file under the repository, or
/// the name of one of `lab/scenarios/`.
fn resolve_scenario(arg: &str) -> PathBuf {
    let direct = Path::new(arg);
    if direct.is_file() {
        return direct.to_path_buf();
    }
    let repo = Path::new(REPO);
    if !arg.contains('/') && !arg.ends_with(".toml") {
        return repo.join(SCENARIOS_DIR).join(format!("{arg}.toml"));
    }
    repo.join(arg)
}

/// `flags` are `--keep` and `--no-display`.
fn cmd_run(lab: &Lab, command: &str, arg: &str, flags: (bool, bool)) -> Result<Report> {
    let scenario = scenario::load(&resolve_scenario(arg))?;
    match lab.run_scenario(&scenario, flags.0, flags.1) {
        Ok(data) => ok(command, data),
        Err(failure) => {
            let mut report = Report::failure(command, &failure.error);
            report.data = failure.data;
            Ok(report)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    fn parsed(list: &[&str]) -> Result<Command> {
        parse(args(list))
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn exec_keeps_everything_after_the_marker() {
        let cmd = parsed(&["exec", "vm", "--", "ls", "--json", "-la"]).unwrap();
        assert_eq!(
            cmd,
            Command::Exec("vm".into(), args(&["ls", "--json", "-la"]))
        );
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn json_is_ignored_after_the_marker() {
        let (json, rest) = split_json(&args(&["exec", "vm", "--", "echo", "--json"]));
        assert!(!json);
        assert_eq!(rest, args(&["exec", "vm", "--", "echo", "--json"]));
        let (json, rest) = split_json(&args(&["--json", "ls"]));
        assert!(json);
        assert_eq!(rest, args(&["ls"]));
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn new_reads_its_options() {
        let cmd = parsed(&["new", "--name", "a", "--memory", "512", "--cpus", "1"]).unwrap();
        assert_eq!(
            cmd,
            Command::New(NewOptions {
                name: Some("a".into()),
                memory_mb: Some(512),
                cpus: Some(1),
                display: None
            })
        );
        assert!(parsed(&["new", "--memory", "lots"]).is_err());
        assert!(parsed(&["new", "--name"]).is_err());
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn usage_errors_have_exit_code_126() {
        for bad in [
            &[][..],
            &["bogus"],
            &["rm"],
            &["rm", "a", "b"],
            &["snap"],
            &["snap", "save", "vm"],
            &["image", "x"],
            &["exec", "vm"],
            &["ls", "--what"],
        ] {
            let err = parsed(bad).unwrap_err();
            assert_eq!(err.exit_code(), 126, "{bad:?}");
        }
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn smoke_runs_the_smoke_scenario() {
        assert_eq!(
            parsed(&["smoke", "--keep"]).unwrap(),
            Command::Run {
                command: "smoke",
                scenario: SMOKE.into(),
                keep: true,
                no_display: false
            }
        );
    }

    // verifies: SPEC-0006/AC-2
    #[test]
    fn no_display_is_a_flag_of_run_and_smoke() {
        let run = |flags: &[&str]| parsed(&[&["run", "x"][..], flags].concat()).unwrap();
        assert!(matches!(
            run(&["--no-display"]),
            Command::Run {
                no_display: true,
                ..
            }
        ));
        assert!(matches!(
            run(&[]),
            Command::Run {
                no_display: false,
                ..
            }
        ));
        assert!(matches!(
            parsed(&["smoke", "--no-display", "--keep"]).unwrap(),
            Command::Run {
                no_display: true,
                keep: true,
                ..
            }
        ));
        assert!(parsed(&["new", "--no-display"]).is_err());
        assert!(USAGE.contains("--no-display"));
    }

    // verifies: SPEC-0006/AC-3
    #[test]
    fn the_report_ends_the_human_text_sorted_by_key() {
        let data = json!({"vm": "a", "report": {"tests": "12", "output": "headless"}, "steps": []});
        let lines = human_lines(&data);
        assert_eq!(
            lines[lines.len() - 2..],
            ["output: headless".to_string(), "tests: 12".to_string()]
        );
        assert!(human_lines(&json!({"vm": "a", "report": {}})).ends_with(&["vm: a".to_string()]));
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn scenario_names_resolve_under_the_repository() {
        assert_eq!(
            resolve_scenario("nope"),
            Path::new("/repo/lab/scenarios/nope.toml")
        );
        assert_eq!(
            resolve_scenario("lab/x.toml"),
            Path::new("/repo/lab/x.toml")
        );
    }

    // verifies: internal — command line parsing and rendering
    #[test]
    fn human_lines_list_scalars_and_items() {
        let data = json!({"vm": "a", "vms": [{"name": "a", "running": true}], "none": []});
        let lines = human_lines(&data);
        assert!(lines.contains(&"vm: a".to_string()));
        assert!(lines.contains(&"  name=a running=true".to_string()));
        assert!(lines.contains(&"none: none".to_string()));
    }
}
