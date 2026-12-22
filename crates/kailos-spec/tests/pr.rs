//! Integration tests of the pull request rules of `kailos-spec check --pr`.

mod common;

use common::{Fixture, Run, criteria, event_json, plan_text_n, spec_text_n};
use std::io;

const EARS: &str = "- **AC-1** — WHEN x happens, THE tool SHALL do y.";
const EVENT: &str = ".git/event.json";
const T1: &str = "2026-12-22T09:00:00Z";
const T2: &str = "2026-12-22T10:00:00Z";
const T3: &str = "2026-12-22T11:00:00Z";

fn out_has(run: &Run, needle: &str) -> bool {
    run.stdout.lines().any(|l| l.contains(needle))
}

/// Two T2 specs, maintainers `Alice`, branch `topic` forked from `base`.
fn pr_fixture(name: &str) -> io::Result<Fixture> {
    let fx = Fixture::new(name)?;
    for number in [1, 2] {
        let dir = format!("specs/{number:04}-demo");
        fx.write(
            &format!("{dir}/spec.md"),
            &spec_text_n(number, "approved", &criteria(&[EARS])),
        )?;
        fx.write(
            &format!("{dir}/plan.md"),
            &plan_text_n(number, &["| AC-1 | test | `a` |"], &[]),
        )?;
    }
    fx.write(".github/MAINTAINERS", "# maintainers\nAlice\n")?;
    fx.commit_all("base")?;
    fx.start_topic()?;
    Ok(fx)
}

fn run_pr(fx: &Fixture, event: &str) -> io::Result<Run> {
    fx.write(EVENT, event)?;
    let path = fx.path(EVENT);
    fx.run(&["check", "--base", "base", "--pr", &path.to_string_lossy()])
}

fn with_code(fx: &Fixture) -> io::Result<()> {
    fx.write("crates/demo/src/lib.rs", "pub fn f() {}\n")
}

fn body_run(name: &str, body: Option<&str>) -> io::Result<Run> {
    let fx = pr_fixture(name)?;
    with_code(&fx)?;
    run_pr(&fx, &event_json(body, &[], &[]))
}

// verifies: SPEC-0002/AC-15
#[test]
fn code_change_without_spec_field() -> io::Result<()> {
    let run = body_run("pr-no-field", Some("## What\nsomething\n"))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "pull request:0: spec-field: 1 file(s) under core/"),
        "{}",
        run.stdout
    );
    assert!(out_has(&run, "SPEC-NNNN of an existing spec, T0 or T1"));
    for (name, body) in [("null", None), ("empty", Some(""))] {
        let run = body_run(&format!("pr-no-field-{name}"), body)?;
        assert_eq!(run.code, Some(1), "{name}: {}", run.stdout);
    }
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn spec_field_accepts_t0_t1_and_crlf() -> io::Result<()> {
    for (name, body) in [
        ("t0", "Spec: T0\n"),
        ("t1", "intro\n\nSpec: T1\n"),
        ("crlf", "Spec: T0\r\n\r\n## What\r\nx\r\n"),
        ("parens", "Spec: T1 (mini-spec below)\n"),
    ] {
        let run = body_run(&format!("pr-ok-{name}"), Some(body))?;
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
    }
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn spec_line_markdown_dressing_and_trailing_text_are_accepted() -> io::Result<()> {
    for (index, body) in [
        "- Spec: T0",
        "* Spec: T1",
        "**Spec:** T0",
        "**Spec**: T0",
        "spec: T0",
        "SPEC: T1",
        "Spec: T0.",
        "Spec: T0 — typo",
        "Spec: T0 – typo",
        "Spec: T0 - typo",
        "Spec: T1 (mini-spec below)",
        "Spec: T0, T1.",
    ]
    .iter()
    .enumerate()
    {
        let run = body_run(&format!("pr-dressing-{index}"), Some(body))?;
        let expected = u8::from(body.contains("Gate 2"));
        assert_eq!(
            run.code,
            Some(i32::from(expected)),
            "{body}: {}",
            run.stdout
        );
    }
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn unknown_words_are_refused_in_one_finding() -> io::Result<()> {
    let run = body_run("pr-unknown-words", Some("Spec: nope nada"))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "1 finding"), "{}", run.stdout);
    assert!(out_has(&run, "`nope`, `nada`"), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn spec_field_template_placeholder_and_hidden_lines_do_not_count() -> io::Result<()> {
    let template = "Spec: <!-- SPEC-NNNN for a T2 change, or T0 / T1 (see docs/process/README.md) -->\n\n## What\n";
    let run = body_run("pr-template", Some(template))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "empty `Spec:` line (template placeholder?)"),
        "{}",
        run.stdout
    );
    for (name, body) in [
        ("comment", "<!--\nSpec: T0\n-->\n"),
        ("fence", "```\nSpec: T0\n```\n"),
        ("inline-comment", "text <!-- Spec: T1 --> more\n"),
    ] {
        let run = body_run(&format!("pr-hidden-{name}"), Some(body))?;
        assert_eq!(run.code, Some(1), "{name}: {}", run.stdout);
    }
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn spec_field_must_name_existing_specs() -> io::Result<()> {
    let fx = pr_fixture("pr-unknown-spec")?;
    fx.write("docs/note.md", "text\n")?;
    let run = run_pr(&fx, &event_json(Some("Spec: SPEC-0009"), &[], &[]))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "names SPEC-0009, which does not exist"),
        "{}",
        run.stdout
    );
    let run = run_pr(&fx, &event_json(Some("Spec: nope, T0"), &[], &[]))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "`Spec:` value `nope` is not valid"));
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn no_spec_field_is_needed_without_code_changes() -> io::Result<()> {
    let fx = pr_fixture("pr-docs-only")?;
    fx.write("docs/note.md", "text\n")?;
    fx.write("tools/x.sh", "#!/bin/sh\n")?;
    let run = run_pr(&fx, &event_json(None, &[], &[]))?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-15
#[test]
fn every_code_directory_counts() -> io::Result<()> {
    for dir in ["core", "modules", "installer", "crates"] {
        let fx = pr_fixture(&format!("pr-dir-{dir}"))?;
        fx.write(&format!("{dir}/x/f.txt"), "x\n")?;
        let run = run_pr(&fx, &event_json(None, &[], &[]))?;
        assert_eq!(run.code, Some(1), "{dir}: {}", run.stdout);
    }
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn several_specs_and_free_text_in_parentheses() -> io::Result<()> {
    let fx = pr_fixture("pr-several")?;
    with_code(&fx)?;
    let body = Some("Spec: SPEC-0001, SPEC-0002 (gate 2: plans)\n");
    let events = [("labeled", "spec-approved", "alice", T1)];
    let run = run_pr(&fx, &event_json(body, &["spec-approved"], &events))?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let run = run_pr(&fx, &event_json(body, &[], &[]))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "SPEC-0001, SPEC-0002 is a T2 spec"),
        "{}",
        run.stdout
    );
    Ok(())
}

const BODY: Option<&str> = Some("Spec: SPEC-0001\n");

/// Run with `spec-approved` set (or not) by the given events; returns the run.
fn approval(name: &str, labels: &[&str], events: &[(&str, &str, &str, &str)]) -> io::Result<Run> {
    let fx = pr_fixture(name)?;
    run_pr(&fx, &event_json(BODY, labels, events))
}

// verifies: SPEC-0002/AC-16
#[test]
fn label_missing_or_set_by_non_maintainer() -> io::Result<()> {
    let missing = approval("pr-label-missing", &[], &[])?;
    assert_eq!(missing.code, Some(1), "{}", missing.stdout);
    assert!(out_has(
        &missing,
        "pull request:0: approval: label `spec-approved` is missing"
    ));

    let other = approval(
        "pr-label-other",
        &["spec-approved"],
        &[("labeled", "spec-approved", "bob", T1)],
    )?;
    assert_eq!(other.code, Some(1), "{}", other.stdout);
    assert!(
        out_has(&other, "was set by `bob`, who is not a maintainer"),
        "{}",
        other.stdout
    );
    assert!(!out_has(&other, "is missing"));

    let ok = approval(
        "pr-label-ok",
        &["spec-approved"],
        &[("labeled", "spec-approved", "alice", T1)],
    )?;
    assert_eq!(ok.code, Some(0), "{}", ok.stdout);
    let case = approval(
        "pr-label-case",
        &["spec-approved"],
        &[("labeled", "spec-approved", "ALICE", T1)],
    )?;
    assert_eq!(case.code, Some(0), "{}", case.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn latest_labeled_event_decides() -> io::Result<()> {
    let readded_by_other = approval(
        "pr-label-readded",
        &["spec-approved"],
        &[
            ("labeled", "spec-approved", "alice", T1),
            ("unlabeled", "spec-approved", "alice", T2),
            ("labeled", "spec-approved", "bob", T3),
        ],
    )?;
    assert_eq!(
        readded_by_other.code,
        Some(1),
        "{}",
        readded_by_other.stdout
    );
    // Events out of order in the file: time wins, not position.
    let readded_by_maintainer = approval(
        "pr-label-readded-maintainer",
        &["spec-approved"],
        &[
            ("labeled", "spec-approved", "alice", T3),
            ("labeled", "spec-approved", "bob", T1),
            ("unlabeled", "spec-approved", "bob", T2),
        ],
    )?;
    assert_eq!(
        readded_by_maintainer.code,
        Some(0),
        "{}",
        readded_by_maintainer.stdout
    );
    // Removed and not set again: the current labels say it is missing.
    let removed = approval(
        "pr-label-removed",
        &[],
        &[
            ("labeled", "spec-approved", "alice", T1),
            ("unlabeled", "spec-approved", "alice", T2),
        ],
    )?;
    assert_eq!(removed.code, Some(1), "{}", removed.stdout);
    assert!(out_has(&removed, "is missing"));
    // Another label by a maintainer does not count.
    let wrong_label = approval(
        "pr-label-wrong",
        &["spec-approved"],
        &[("labeled", "no-behaviour-change", "alice", T1)],
    )?;
    assert_eq!(wrong_label.code, Some(1), "{}", wrong_label.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn equal_timestamps_between_labeled_events_the_later_one_in_the_file_wins() -> io::Result<()> {
    let bob_last = approval(
        "pr-label-tie-bob",
        &["spec-approved"],
        &[
            ("labeled", "spec-approved", "alice", T1),
            ("labeled", "spec-approved", "bob", T1),
        ],
    )?;
    assert_eq!(bob_last.code, Some(1), "{}", bob_last.stdout);
    let alice_last = approval(
        "pr-label-tie-alice",
        &["spec-approved"],
        &[
            ("labeled", "spec-approved", "bob", T1),
            ("labeled", "spec-approved", "alice", T1),
        ],
    )?;
    assert_eq!(alice_last.code, Some(0), "{}", alice_last.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn author_cannot_add_themselves_to_maintainers() -> io::Result<()> {
    let fx = pr_fixture("pr-self-maintainer")?;
    fx.write(".github/MAINTAINERS", "Alice\nBob\n")?;
    let events = [("labeled", "spec-approved", "bob", T1)];
    let run = run_pr(&fx, &event_json(BODY, &["spec-approved"], &events))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "was set by `bob`"));
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn maintainers_file_falls_back_to_the_working_tree_only_without_a_base_file() -> io::Result<()> {
    let fx = Fixture::new("pr-maintainers-fallback")?;
    let dir = "specs/0001-demo";
    fx.write(
        &format!("{dir}/spec.md"),
        &spec_text_n(1, "approved", &criteria(&[EARS])),
    )?;
    fx.write(
        &format!("{dir}/plan.md"),
        &plan_text_n(1, &["| AC-1 | test | `a` |"], &[]),
    )?;
    fx.commit_all("base")?;
    fx.start_topic()?;
    let events = [("labeled", "spec-approved", "bob", T1)];
    let event = event_json(BODY, &["spec-approved"], &events);
    let neither = run_pr(&fx, &event)?;
    assert_eq!(neither.code, Some(2), "{}", neither.stdout);
    assert!(
        neither.stderr.contains(".github/MAINTAINERS"),
        "{}",
        neither.stderr
    );
    fx.write(".github/MAINTAINERS", "Bob\n")?;
    let fallback = run_pr(&fx, &event)?;
    assert_eq!(fallback.code, Some(0), "{}", fallback.stdout);
    assert!(
        out_has(
            &fallback,
            "note: .github/MAINTAINERS does not exist at the base revision"
        ),
        "the fallback must be visible: {}",
        fallback.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn untrusted_values_never_start_an_output_line() -> io::Result<()> {
    let fx = pr_fixture("pr-injection")?;
    with_code(&fx)?;
    let evil = "::error::boom";
    let body = format!("Spec: {evil}\n{evil}\n");
    let actor = format!("bob\n{evil}\u{1b}[31m");
    let events = [("labeled", "spec-approved", actor.as_str(), T1)];
    let run = run_pr(&fx, &event_json(Some(&body), &["spec-approved"], &events))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        run.stdout.lines().all(|l| !l.starts_with("::")),
        "{}",
        run.stdout
    );
    assert!(!run.stdout.contains('\u{1b}'));
    let named = pr_fixture("pr-injection-actor")?;
    let run = run_pr(&named, &event_json(BODY, &["spec-approved"], &events))?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        run.stdout.lines().all(|l| !l.starts_with("::")),
        "{}",
        run.stdout
    );
    assert!(out_has(&run, "bob ::error::boom"));
    Ok(())
}

// verifies: SPEC-0002/AC-16
#[test]
fn malformed_event_is_a_usage_error_naming_the_field() -> io::Result<()> {
    let fx = pr_fixture("pr-malformed")?;
    let bad_date = event_json(BODY, &[], &[("labeled", "x", "alice", "yesterday")]);
    let run = run_pr(&fx, &bad_date)?;
    assert_eq!(run.code, Some(2), "{}", run.stdout);
    assert!(
        run.stderr.contains("label_events[0].created_at"),
        "{}",
        run.stderr
    );
    let run = run_pr(&fx, "{\"labels\": \"spec-approved\"}")?;
    assert_eq!(run.code, Some(2));
    assert!(
        run.stderr.contains("labels") || run.stderr.contains("invalid type"),
        "{}",
        run.stderr
    );
    Ok(())
}
