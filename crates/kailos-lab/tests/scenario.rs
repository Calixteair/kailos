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
        Ok(GuestOutput {
            stdout: String::new(),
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

// verifies: SPEC-0005/AC-8
#[test]
fn stops_at_first_failed_step() {
    let bed = FakeBed {
        codes: vec![("false", 1)],
        ..FakeBed::default()
    };
    let scenario = parse(THREE_STEPS);
    let err = run_steps(&bed, "vm", &scenario.steps).unwrap_err();
    let LabError::StepFailed { step, detail } = &err else {
        panic!("expected StepFailed, got {err}");
    };
    assert_eq!(step, "second");
    assert!(detail.contains("exit code 1"), "{detail}");
    assert!(detail.contains("boom"), "{detail}");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        bed.calls(),
        ["exec echo one", "exec false"],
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
    let done = run_steps(&bed, "vm", &scenario.steps).unwrap();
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
    let LabError::StepFailed { step, detail } = run_steps(&bed, "vm", &scenario.steps).unwrap_err()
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
