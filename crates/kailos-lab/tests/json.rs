//! `--json` prints exactly one JSON object per command, errors included
//! (SPEC-0005/AC-18). Runs the real binary on an empty data root: no VM, no KVM.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::process::{Command, Output};

use kailos_lab::vm::testing::TempDir;
use serde_json::Value;

fn lab(dir: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kailos-lab"))
        .args(args)
        .env("KAILOS_LAB_DATA", dir.path().join("data"))
        .env("KAILOS_LAB_OUT", dir.path().join("out"))
        .output()
        .expect("run kailos-lab")
}

/// Stdout must be one JSON object followed by a newline, with the contract keys.
fn object(out: &Output) -> Value {
    let text = String::from_utf8(out.stdout.clone()).expect("utf-8");
    assert_eq!(text.lines().count(), 1, "one line only: {text:?}");
    let value: Value = serde_json::from_str(&text).expect("json");
    for key in ["command", "ok", "source", "exit_code", "data", "error"] {
        assert!(value.get(key).is_some(), "missing `{key}` in {text}");
    }
    assert_eq!(value["exit_code"], out.status.code().expect("exit code"));
    value
}

fn json(args: &[&str]) -> (Value, Output) {
    let dir = TempDir::new("json");
    let mut full = vec!["--json"];
    full.extend_from_slice(args);
    let out = lab(&dir, &full);
    (object(&out), out)
}

// verifies: SPEC-0005/AC-18
#[test]
fn commands_that_need_no_vm_print_one_object() {
    for (args, command) in [
        (&["ls"][..], "ls"),
        (&["image", "ls"], "image-ls"),
        (&["--version"], "version"),
        (&["--help"], "help"),
    ] {
        let (value, out) = json(args);
        assert_eq!(value["command"], command);
        assert_eq!(value["ok"], true, "{args:?}");
        assert_eq!(value["source"], "lab");
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stderr.is_empty(), "{args:?}");
    }
}

// verifies: SPEC-0005/AC-18
#[test]
fn ls_lists_an_empty_lab() {
    let (value, _) = json(&["ls"]);
    assert_eq!(value["data"]["vms"], serde_json::json!([]));
}

// verifies: SPEC-0005/AC-18
#[test]
fn unknown_vms_snapshots_and_scenarios_exit_127() {
    for args in [
        &["rm", "ghost"][..],
        &["stop", "ghost"],
        &["exec", "ghost", "--", "true"],
        &["shot", "ghost"],
        &["key", "ghost", "ret"],
        &["type", "ghost", "x"],
        &["push", "ghost", "a", "b"],
        &["snap", "ls", "ghost"],
        &["snap", "save", "ghost", "s"],
        &["snap", "restore", "ghost", "s"],
        &["logs", "ghost"],
        &["run", "no-such-scenario"],
    ] {
        let (value, out) = json(args);
        assert_eq!(out.status.code(), Some(127), "{args:?}: {value}");
        assert_eq!(value["ok"], false);
        assert_eq!(value["source"], "lab");
        let error = value["error"].as_str().expect("an error message");
        if args[0] != "run" {
            // The VM is looked up before anything else (a local file, a state).
            assert!(error.contains("VM `ghost`"), "{args:?}: {error}");
        }
    }
}

// verifies: SPEC-0005/AC-18
#[test]
fn usage_errors_exit_126_with_one_object() {
    for args in [
        &["bogus"][..],
        &["rm"],
        &["new", "--memory", "lots"],
        &["snap"],
        &["exec", "vm"],
        &["Bad_Name", "x"],
    ] {
        let (value, out) = json(args);
        assert_eq!(out.status.code(), Some(126), "{args:?}: {value}");
        assert_eq!(value["ok"], false);
    }
}

// verifies: internal — output format details
#[test]
fn invalid_vm_names_are_usage_errors() {
    let (value, out) = json(&["rm", "../etc"]);
    assert_eq!(out.status.code(), Some(126), "{value}");
}

// verifies: internal — output format details
#[test]
fn without_json_errors_go_to_stderr_and_stdout_stays_empty() {
    let dir = TempDir::new("human");
    let out = lab(&dir, &["rm", "ghost"]);
    assert_eq!(out.status.code(), Some(127));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("ghost"));
}

// verifies: internal — output format details
#[test]
fn version_without_json_is_one_line() {
    let dir = TempDir::new("version");
    let out = lab(&dir, &["--version"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.trim(),
        format!("kailos-lab {}", env!("CARGO_PKG_VERSION"))
    );
}
