//! Scenario format and engine, without a VM (SPEC-0005/AC-8).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use kailos_lab::error::{LabError, Result};
use kailos_lab::guest::GuestOutput;
use kailos_lab::scenario::{Action, Bed, Scenario, run_steps};

/// A bed that records every call and answers `exec` from a script by command.
#[derive(Default)]
struct FakeBed {
    calls: RefCell<Vec<String>>,
    /// Exit code of `exec`/`wait` for a command (default 0).
    codes: Vec<(&'static str, i32)>,
    /// `wait` of this command succeeds from this attempt on.
    ready_after: Option<(&'static str, usize)>,
    /// Standard output of `exec`/`wait` for a command (default empty).
    stdouts: Vec<(&'static str, &'static str)>,
    /// Host paths the uniform check rejects.
    uniform: Vec<&'static str>,
    attempts: RefCell<usize>,
}

impl FakeBed {
    fn log(&self, call: impl Into<String>) {
        self.calls.borrow_mut().push(call.into());
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl Bed for FakeBed {
    fn exec(&self, _vm: &str, argv: &[String], _timeout: Duration) -> Result<GuestOutput> {
        let cmd = argv.join(" ");
        self.log(format!("exec {cmd}"));
        let mut code = self
            .codes
            .iter()
            .find(|(c, _)| *c == cmd)
            .map_or(0, |(_, code)| *code);
        if let Some((c, after)) = self.ready_after
            && c == cmd
        {
            *self.attempts.borrow_mut() += 1;
            code = i32::from(*self.attempts.borrow() < after);
        }
        let stdout = self
            .stdouts
            .iter()
            .find(|(c, _)| *c == cmd)
            .map_or("", |(_, out)| out);
        Ok(GuestOutput {
            stdout: stdout.into(),
            stderr: "boom".into(),
            code,
        })
    }

    fn push(&self, _vm: &str, src: &Path, dest: &str, _timeout: Duration) -> Result<()> {
        self.log(format!("push {} {dest}", src.display()));
        Ok(())
    }

    fn key(&self, _vm: &str, keys: &[String]) -> Result<()> {
        self.log(format!("key {}", keys.join("+")));
        Ok(())
    }

    fn type_text(&self, _vm: &str, text: &str) -> Result<()> {
        self.log(format!("type {text}"));
        Ok(())
    }

    fn pull(&self, _vm: &str, src: &str, label: &str, _timeout: Duration) -> Result<String> {
        self.log(format!("pull {src} {label}"));
        Ok(format!("out/lab/vm/{label}.png"))
    }

    fn not_uniform(&self, host_path: &str) -> Result<()> {
        self.log(format!("check {host_path}"));
        if self.uniform.contains(&host_path) {
            return Err(LabError::Env(
                "screenshot is a single uniform colour (#000000)".into(),
            ));
        }
        Ok(())
    }

    fn shot(&self, _vm: &str, label: &str) -> Result<String> {
        self.log(format!("shot {label}"));
        Ok(format!("out/lab/vm/shot-{label}.png"))
    }

    fn reboot(&self, _vm: &str, _timeout: Duration) -> Result<()> {
        self.log("reboot");
        Ok(())
    }

    fn snap(&self, _vm: &str, name: &str, _timeout: Duration) -> Result<()> {
        self.log(format!("snap {name}"));
        Ok(())
    }

    fn save_log(&self, vm: &str, name: &str, stdout: &str, stderr: &str) -> Result<String> {
        self.log(format!("save_log {name} [{stdout}] [{stderr}]"));
        Ok(format!("out/lab/{vm}/{name}.log"))
    }

    fn pause(&self, _duration: Duration) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn parse(text: &str) -> Scenario {
    Scenario::parse("t", text).expect("valid scenario")
}

const THREE_STEPS: &str = r#"
[[step]]
name = "first"
exec = ["echo", "one"]

[[step]]
name = "second"
exec = ["false"]

[[step]]
name = "third"
exec = ["echo", "three"]
"#;

// verifies: SPEC-0006/AC-4
#[test]
fn a_failed_step_saves_its_full_output_and_names_the_file() {
    let bed = FakeBed {
        codes: vec![("false", 1)],
        stdouts: vec![("false", "out text")],
        ..FakeBed::default()
    };
    let err = run_steps(&bed, "vm", &parse(THREE_STEPS).steps).unwrap_err();
    let LabError::StepFailed { detail, log, .. } = &err else {
        panic!("expected StepFailed, got {err}");
    };
    assert!(
        detail.ends_with("(full output: out/lab/vm/step-2.log)"),
        "{detail}"
    );
    assert_eq!(log.as_deref(), Some("out/lab/vm/step-2.log"));
    assert!(
        bed.calls()
            .contains(&"save_log step-2 [out text] [boom]".to_string())
    );
}

// verifies: SPEC-0006/AC-4
#[test]
fn a_timed_out_wait_saves_the_last_attempt_output() {
    let bed = FakeBed {
        codes: vec![("never", 1)],
        ..FakeBed::default()
    };
    let scenario = parse("[[step]]\nname = \"boot\"\nwait = [\"never\"]\ntimeout = 1\n");
    let LabError::StepFailed { detail, log, .. } =
        run_steps(&bed, "vm", &scenario.steps).unwrap_err()
    else {
        panic!("expected StepFailed");
    };
    assert!(
        detail.contains("(full output: out/lab/vm/step-1.log)"),
        "{detail}"
    );
    assert_eq!(log.as_deref(), Some("out/lab/vm/step-1.log"));
}

// verifies: SPEC-0006/AC-4
#[test]
fn a_recovered_pull_lists_its_fallback_output() {
    let bed = FakeBed {
        uniform: vec!["out/lab/vm/black.png"],
        ..FakeBed::default()
    };
    let scenario = parse(
        r#"
[[step]]
name = "fetch"
pull = { src = "/tmp/black.png", label = "black" }
check = "not_uniform"
else = [{ name = "again", pull = { src = "/tmp/b.png", label = "again" } }]
"#,
    );
    let run = run_steps(&bed, "vm", &scenario.steps).unwrap();
    assert_eq!(run.steps.len(), 2);
    assert!(run.steps[0].error.as_deref().unwrap().contains("uniform"));
    assert!(run.steps[1].fallback);
    assert_eq!(run.steps[1].output.as_deref(), Some("out/lab/vm/again.png"));
}

// verifies: SPEC-0005/AC-8
#[test]
fn stops_at_first_failed_step() {
    let bed = FakeBed {
        codes: vec![("false", 1)],
        ..FakeBed::default()
    };
    let scenario = parse(THREE_STEPS);
    let err = run_steps(&bed, "vm", &scenario.steps).unwrap_err();
    let LabError::StepFailed { step, detail, .. } = &err else {
        panic!("expected StepFailed, got {err}");
    };
    assert_eq!(step, "second");
    assert!(detail.contains("exit code 1"), "{detail}");
    assert!(detail.contains("boom"), "{detail}");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        bed.calls(),
        ["exec echo one", "exec false", "save_log step-2 [] [boom]"],
        "third never runs"
    );
}

// verifies: SPEC-0005/AC-8
#[test]
fn every_action_runs_in_order_on_success() {
    let scenario = parse(
        r#"
[[step]]
push = { src = "lab/a.txt", dest = "/tmp/a" }
[[step]]
key = ["ctrl-alt-f2"]
[[step]]
type = "ls"
[[step]]
shot = "after"
[[step]]
snap = "base"
[[step]]
reboot = true
[[step]]
exec = ["sh", "-c", "exit 3"]
expect_code = 3
"#,
    );
    let bed = FakeBed {
        codes: vec![("sh -c exit 3", 3)],
        ..FakeBed::default()
    };
    let done = run_steps(&bed, "vm", &scenario.steps).unwrap().steps;
    assert_eq!(done.len(), 7);
    assert_eq!(done[3].output.as_deref(), Some("out/lab/vm/shot-after.png"));
    assert_eq!(
        bed.calls(),
        [
            "push lab/a.txt /tmp/a",
            "key ctrl-alt-f2",
            "type ls",
            "shot after",
            "snap base",
            "reboot",
            "exec sh -c exit 3"
        ]
    );
}

// verifies: SPEC-0005/AC-8
#[test]
fn wait_retries_until_the_command_succeeds() {
    let bed = FakeBed {
        ready_after: Some(("ready", 3)),
        ..FakeBed::default()
    };
    let scenario = parse("[[step]]\nname = \"w\"\nwait = [\"ready\"]\ntimeout = 30\n");
    run_steps(&bed, "vm", &scenario.steps).unwrap();
    assert_eq!(bed.calls().len(), 3);
}

// verifies: SPEC-0005/AC-9
#[test]
fn wait_times_out_and_names_its_step() {
    let bed = FakeBed {
        codes: vec![("never", 1)],
        ..FakeBed::default()
    };
    let scenario = parse("[[step]]\nname = \"boot\"\nwait = [\"never\"]\ntimeout = 1\n");
    let LabError::StepFailed { step, detail, .. } =
        run_steps(&bed, "vm", &scenario.steps).unwrap_err()
    else {
        panic!("expected StepFailed");
    };
    assert_eq!(step, "boot");
    assert!(detail.contains("timed out after 1s"), "{detail}");
}

// verifies: SPEC-0005/AC-8
#[test]
fn a_wrong_exit_code_names_the_expected_one() {
    let bed = FakeBed::default();
    let scenario = parse("[[step]]\nexec = [\"true\"]\nexpect_code = 7\n");
    let err = run_steps(&bed, "vm", &scenario.steps).unwrap_err();
    assert!(err.to_string().contains("expected 7"), "{err}");
    assert!(err.to_string().contains("step 1"), "{err}");
}

// verifies: internal — scenario format
#[test]
fn format_defaults_and_vm_options() {
    let scenario =
        parse("[vm]\nname = \"x\"\nmemory = 1024\ncpus = 1\n[[step]]\nwait = [\"true\"]\n");
    assert_eq!(scenario.vm.name.as_deref(), Some("x"));
    assert_eq!(scenario.vm.memory, Some(1024));
    assert_eq!(scenario.steps[0].timeout, Duration::from_secs(60));
    assert!(matches!(scenario.steps[0].action, Action::Wait { .. }));
}

// verifies: internal — scenario format
#[test]
fn malformed_scenarios_are_usage_errors() {
    for text in [
        "",
        "[[step]]\nname = \"none\"\n",
        "[[step]]\nexec = [\"a\"]\nwait = [\"b\"]\n",
        "[[step]]\nexec = []\n",
        "[[step]]\nshot = \"Bad Label\"\n",
        "[[step]]\nshot = \"ok\"\nexpect_code = 1\n",
        "[[step]]\nreboot = false\n",
        "[[step]]\nexec = [\"a\"]\ntimeout = 0\n",
        "[[step]]\nexec = [\"a\"]\nunknown = 1\n",
        "[vm]\nname = \"BAD\"\n[[step]]\nexec = [\"a\"]\n",
    ] {
        let err = Scenario::parse("t", text).unwrap_err();
        assert_eq!(err.exit_code(), 126, "{text:?}: {err}");
    }
}

// verifies: internal — the shipped scenario parses
#[test]
fn the_smoke_scenario_of_the_repository_is_valid() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lab/scenarios/smoke.toml");
    let scenario = kailos_lab::scenario::load(&path).unwrap();
    assert_eq!(scenario.name, "smoke");
    assert!(
        scenario
            .steps
            .iter()
            .any(|s| matches!(s.action, Action::Shot(_)))
    );
}

// verifies: internal — scenario loading errors
#[test]
fn a_missing_scenario_is_not_found() {
    let err = kailos_lab::scenario::load(Path::new("/nonexistent/x.toml")).unwrap_err();
    assert_eq!(err.exit_code(), 127);
}

const FALLBACK: &str = r#"
[[step]]
name = "primary"
exec = ["primary"]
report = { key = "output", value = "primary" }
else = [
  { name = "plan b", exec = ["planb"], report = { key = "output", value = "fallback" } },
  { name = "plan c", exec = ["planc"] },
]

[[step]]
name = "after"
exec = ["after"]
"#;

// verifies: SPEC-0005/AC-8
#[test]
fn a_fallback_recovers_the_step_and_the_scenario_goes_on() {
    let bed = FakeBed {
        codes: vec![("primary", 1)],
        ..FakeBed::default()
    };
    let run = run_steps(&bed, "vm", &parse(FALLBACK).steps).unwrap();
    assert_eq!(
        bed.calls(),
        [
            "exec primary",
            "save_log step-1 [] [boom]",
            "exec planb",
            "exec planc",
            "exec after"
        ]
    );
    let listed: Vec<_> = run
        .steps
        .iter()
        .map(|s| (s.name.as_str(), s.recovered, s.fallback))
        .collect();
    assert_eq!(
        listed,
        [
            ("primary", true, false),
            ("plan b", false, true),
            ("plan c", false, true),
            ("after", false, false)
        ]
    );
    let error = run.steps[0].error.as_deref().unwrap();
    assert!(error.contains("exit code 1"), "{error}");
    assert!(
        error.contains("full output: out/lab/vm/step-1.log"),
        "{error}"
    );
    assert_eq!(
        run.report["output"], "fallback",
        "the failed step reports nothing"
    );
}

// verifies: SPEC-0005/AC-8
#[test]
fn fallback_steps_do_not_run_when_the_step_succeeds() {
    let bed = FakeBed::default();
    let run = run_steps(&bed, "vm", &parse(FALLBACK).steps).unwrap();
    assert_eq!(bed.calls(), ["exec primary", "exec after"]);
    assert!(run.steps.iter().all(|s| !s.recovered));
    assert_eq!(run.report["output"], "primary");
}

// verifies: SPEC-0005/AC-8
#[test]
fn a_failing_fallback_stops_the_scenario_and_names_itself() {
    let bed = FakeBed {
        codes: vec![("primary", 1), ("planb", 2)],
        ..FakeBed::default()
    };
    let err = run_steps(&bed, "vm", &parse(FALLBACK).steps).unwrap_err();
    let LabError::StepFailed { step, detail, .. } = &err else {
        panic!("expected StepFailed, got {err}");
    };
    assert_eq!(step, "plan b");
    assert!(detail.contains("exit code 2"), "{detail}");
    assert_eq!(
        bed.calls(),
        [
            "exec primary",
            "save_log step-1 [] [boom]",
            "exec planb",
            "save_log step-1-else-1 [] [boom]"
        ]
    );
    assert!(detail.contains("out/lab/vm/step-1-else-1.log"), "{detail}");
}

// verifies: SPEC-0005/AC-8
#[test]
fn a_step_without_fallback_still_stops_the_scenario() {
    let bed = FakeBed {
        codes: vec![("false", 1)],
        ..FakeBed::default()
    };
    let text = format!(
        "{THREE_STEPS}\n[[step]]\nname = \"x\"\nexec = [\"x\"]\nelse = [{{ exec = [\"y\"] }}]\n"
    );
    let err = run_steps(&bed, "vm", &parse(&text).steps).unwrap_err();
    assert!(err.to_string().contains("`second`"), "{err}");
    assert_eq!(
        bed.calls(),
        ["exec echo one", "exec false", "save_log step-2 [] [boom]"]
    );
}

// verifies: SPEC-0006/AC-3
#[test]
fn report_takes_a_value_or_the_last_stdout_line() {
    let bed = FakeBed {
        stdouts: vec![("count", "noise\n  12 passed \n\n"), ("ready", "x\ny\n")],
        ..FakeBed::default()
    };
    let scenario = parse(
        r#"
[[step]]
exec = ["count"]
report = { key = "tests", stdout = "last_line" }
[[step]]
wait = ["ready"]
report = { key = "wait", stdout = "last_line" }
[[step]]
exec = ["true"]
report = { key = "mode", value = "fixed" }
[[step]]
exec = ["quiet"]
report = { key = "empty", stdout = "last_line" }
"#,
    );
    let report = run_steps(&bed, "vm", &scenario.steps).unwrap().report;
    let got: Vec<_> = report
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("empty", ""),
            ("mode", "fixed"),
            ("tests", "12 passed"),
            ("wait", "y")
        ]
    );
}

// verifies: SPEC-0006/AC-3
#[test]
fn a_later_step_overwrites_a_key_and_a_failed_step_sets_none() {
    let bed = FakeBed {
        codes: vec![("bad", 1)],
        ..FakeBed::default()
    };
    let scenario = parse(
        r#"
[[step]]
exec = ["a"]
report = { key = "k", value = "one" }
[[step]]
exec = ["b"]
report = { key = "k", value = "two" }
[[step]]
exec = ["bad"]
report = { key = "k", value = "three" }
else = [{ exec = ["ok"] }]
"#,
    );
    let run = run_steps(&bed, "vm", &scenario.steps).unwrap();
    assert_eq!(run.report.len(), 1);
    assert_eq!(run.report["k"], "two");
}

// verifies: SPEC-0006/AC-4
#[test]
fn pull_copies_a_guest_file_and_a_uniform_check_triggers_the_fallback() {
    let bed = FakeBed {
        uniform: vec!["out/lab/vm/black.png"],
        ..FakeBed::default()
    };
    let scenario = parse(
        r#"
[[step]]
name = "fetch"
pull = { src = "/tmp/black.png", label = "black" }
check = "not_uniform"
else = [{ name = "again", shot = "again", check = "not_uniform" }]
"#,
    );
    let run = run_steps(&bed, "vm", &scenario.steps).unwrap();
    assert_eq!(
        bed.calls(),
        [
            "pull /tmp/black.png black",
            "check out/lab/vm/black.png",
            "shot again",
            "check out/lab/vm/shot-again.png"
        ]
    );
    assert!(run.steps[0].recovered);
}

// verifies: SPEC-0006/AC-4
#[test]
fn a_uniform_screenshot_fails_its_step_with_the_colour() {
    let bed = FakeBed {
        uniform: vec!["out/lab/vm/shot-s.png"],
        ..FakeBed::default()
    };
    let scenario = parse("[[step]]\nname = \"s\"\nshot = \"s\"\ncheck = \"not_uniform\"\n");
    let err = run_steps(&bed, "vm", &scenario.steps).unwrap_err();
    assert!(
        err.to_string().contains("single uniform colour (#000000)"),
        "{err}"
    );
}

// verifies: SPEC-0006/AC-3
#[test]
fn fallbacks_report_and_pull_parse_errors_are_usage_errors() {
    for text in [
        "[[step]]\nexec = [\"a\"]\nelse = [{ exec = [\"b\"], else = [{ exec = [\"c\"] }] }]\n",
        "[[step]]\nexec = [\"a\"]\nelse = []\n",
        "[[step]]\nshot = \"s\"\nreport = { key = \"k\", stdout = \"last_line\" }\n",
        "[[step]]\nexec = [\"a\"]\nreport = { key = \"k\", stdout = \"all\" }\n",
        "[[step]]\nexec = [\"a\"]\nreport = { key = \"k\" }\n",
        "[[step]]\nexec = [\"a\"]\nreport = { key = \"k\", value = \"v\", stdout = \"last_line\" }\n",
        "[[step]]\nexec = [\"a\"]\nreport = { key = \"\", value = \"v\" }\n",
        "[[step]]\nexec = [\"a\"]\ncheck = \"not_uniform\"\n",
        "[[step]]\nshot = \"s\"\ncheck = \"other\"\n",
        "[[step]]\npull = { src = \"\", label = \"p\" }\n",
        "[[step]]\npull = { src = \"/a\", label = \"Bad Label\" }\n",
    ] {
        let err = Scenario::parse("t", text).unwrap_err();
        assert_eq!(err.exit_code(), 126, "{text:?}: {err}");
    }
}

// verifies: internal — scenario format
#[test]
fn display_defaults_to_unset_and_parses_both_values() {
    let text = |v: &str| format!("[vm]\n{v}\n[[step]]\nexec = [\"a\"]\n");
    assert_eq!(parse(&text("")).vm.display, None);
    assert_eq!(parse(&text("display = false")).vm.display, Some(false));
    assert_eq!(parse(&text("display = true")).vm.display, Some(true));
}
