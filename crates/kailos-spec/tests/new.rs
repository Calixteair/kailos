//! Integration tests of `kailos-spec new` on fixture repositories.

mod common;

use common::Fixture;
use std::io;

// verifies: SPEC-0002/AC-10
#[test]
fn new_spec_passes_check() -> io::Result<()> {
    let fx = Fixture::new("new-spec")?;
    fx.write_templates()?;
    let run = fx.run(&["new", "my-feature"])?;
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stdout.contains("specs/0001-my-feature"),
        "{}",
        run.stdout
    );
    let spec = fx.read("specs/0001-my-feature/spec.md")?;
    assert!(spec.contains("id: SPEC-0001\n"), "{spec}");
    assert!(spec.contains("# SPEC-0001 — Title"), "{spec}");
    assert!(!spec.contains("YYYY-MM-DD"), "{spec}");
    assert!(
        fx.read("specs/0001-my-feature/plan.md")?
            .contains("spec: SPEC-0001\n")
    );
    assert!(fx.exists("specs/0001-my-feature/tasks.md"));
    assert_eq!(fx.run(&["new", "second"])?.code, Some(0));
    let check = fx.run(&["check"])?;
    assert_eq!(check.code, Some(0), "{}", check.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-10
#[test]
fn placeholder_author_is_accepted_for_draft_only() -> io::Result<()> {
    let fx = Fixture::new("new-approved")?;
    fx.write_templates()?;
    fx.run(&["new", "demo"])?;
    let spec = fx.read("specs/0001-demo/spec.md")?;
    let placeholder: Vec<String> = spec
        .lines()
        .map(|l| {
            if l.starts_with("author:") {
                "author: <github-handle>".to_owned()
            } else {
                l.to_owned()
            }
        })
        .collect();
    let draft = placeholder.join("\n") + "\n";
    fx.write("specs/0001-demo/spec.md", &draft)?;
    assert_eq!(fx.run(&["check"])?.code, Some(0));
    fx.write(
        "specs/0001-demo/spec.md",
        &draft.replace("status: draft", "status: clarified"),
    )?;
    let check = fx.run(&["check"])?;
    assert_eq!(check.code, Some(1), "{}", check.stdout);
    assert!(
        check
            .stdout
            .contains("spec.md:6: header: `author` must be a GitHub handle"),
        "{}",
        check.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-10
#[test]
fn new_takes_the_number_after_the_highest_and_refuses_bad_input() -> io::Result<()> {
    let fx = Fixture::new("new-refuse")?;
    assert_eq!(fx.run(&["new", "demo"])?.code, Some(2));
    fx.write_templates()?;
    for slug in ["Bad", "a_b", "-x", "../x"] {
        let run = fx.run(&["new", slug])?;
        assert_eq!(run.code, Some(2), "{slug}");
    }
    assert!(!fx.exists("specs/0001-bad"));
    fx.write("specs/0007-gap/notes.txt", "x\n")?;
    let run = fx.run(&["new", "after-gap"])?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(fx.exists("specs/0008-after-gap/spec.md"));
    Ok(())
}
