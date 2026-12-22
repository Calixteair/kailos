//! Integration tests of `kailos-spec check` on fixture repositories.

mod common;

use common::{Fixture, Run, criteria, plan_text, spec_text};
use std::io;

const EARS_OK: &str = "- **AC-1** — WHEN x happens, THE tool SHALL do y.";
const EARS_OK2: &str = "- **AC-2** — IF a thing fails, THEN THE tool SHALL say so.";

/// A valid approved spec with two criteria and a complete plan.
fn base(fx: &Fixture) -> io::Result<()> {
    fx.write(
        "specs/0001-demo/spec.md",
        &spec_text("approved", &criteria(&[EARS_OK, EARS_OK2])),
    )?;
    fx.write(
        "specs/0001-demo/plan.md",
        &plan_text(&["| AC-1 | test | `a` |", "| AC-2 | test | `b` |"]),
    )
}

fn has_finding(run: &Run, needle: &str) -> bool {
    run.stdout.lines().any(|l| l.contains(needle))
}

// verifies: SPEC-0002/AC-1
#[test]
fn missing_verification_row() -> io::Result<()> {
    let fx = Fixture::new("missing-row")?;
    base(&fx)?;
    assert_eq!(fx.run(&["check"])?.code, Some(0));
    fx.write(
        "specs/0001-demo/plan.md",
        &plan_text(&["| AC-1, AC-9 | test | `a` |"]),
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(&run, "specs/0001-demo/spec.md:"),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "SPEC-0001 AC-2 has no row"),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "AC-9, which SPEC-0001 does not have"),
        "{}",
        run.stdout
    );
    fx.write(
        "specs/0001-demo/plan.md",
        &plan_text(&["| AC-1 to AC-2 | test | `a` |"]),
    )?;
    assert_eq!(fx.run(&["check"])?.code, Some(0));
    Ok(())
}

// verifies: SPEC-0002/AC-1
#[test]
fn planned_spec_without_plan_fails() -> io::Result<()> {
    let fx = Fixture::new("planned-no-plan")?;
    fx.write(
        "specs/0001-demo/spec.md",
        &spec_text("planned", &criteria(&[EARS_OK])),
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1));
    assert!(
        has_finding(&run, "specs/0001-demo/plan.md:1: verification"),
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-2
#[test]
fn citation_of_unknown_criterion() -> io::Result<()> {
    let fx = Fixture::new("unknown-citation")?;
    base(&fx)?;
    fx.write(
        "crates/demo/tests/t.rs",
        "// verifies: SPEC-0001/AC-1\n#[test]\nfn good() {}\n\n// verifies: SPEC-0001/AC-7, SPEC-0042/AC-1\n#[test]\nfn bad() {}\n",
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(
            &run,
            "crates/demo/tests/t.rs:7: citation-unknown: test `bad` cites SPEC-0001/AC-7"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "test `bad` cites SPEC-0042/AC-1"),
        "{}",
        run.stdout
    );
    assert!(!has_finding(&run, "`good`"));
    Ok(())
}

// verifies: SPEC-0002/AC-3
#[test]
fn test_without_citation() -> io::Result<()> {
    let fx = Fixture::new("no-citation")?;
    base(&fx)?;
    fx.write(
        "crates/demo/tests/t.rs",
        "// verifies: internal — helper\n#[test]\nfn fine() {}\n\n#[tokio::test(flavor = \"current_thread\")]\nasync fn bare() {}\n\n// verifies: internal\n#[test]\nfn no_reason() {}\n\nfn helper() { let s = \"#[test]\"; }\n// #[test]\n",
    )?;
    fx.write(
        "tests/x/a.bats",
        "# verifies: SPEC-0001/AC-2\n@test \"cited\" {\n  true\n}\n\n@test \"uncited\" {\n  true\n}\n",
    )?;
    fx.write(
        "crates/demo/tests/fixtures/skipped.rs",
        "#[test]\nfn ignored() {}\n",
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(
            &run,
            "crates/demo/tests/t.rs:6: citation-missing: test `bare`"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(
            &run,
            "crates/demo/tests/t.rs:10: citation-missing: test `no_reason`"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "tests/x/a.bats:6: citation-missing: test `uncited`"),
        "{}",
        run.stdout
    );
    assert_eq!(run.stdout.matches("citation-").count(), 3, "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-3
#[test]
fn cited_rust_and_bats_tests_pass() -> io::Result<()> {
    let fx = Fixture::new("cited-ok")?;
    base(&fx)?;
    fx.write(
        "crates/demo/src/lib.rs",
        "/// Doc.\n// verifies: SPEC-0001/AC-1\n// verifies: SPEC-0001/AC-2\n#[test]\nfn a() {}\n",
    )?;
    fx.write(
        "tests/x/a.bats",
        "# verifies: internal - helper\n@test \"x\" {\n}\n",
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-5
#[test]
fn invalid_header_reports_line() -> io::Result<()> {
    let fx = Fixture::new("bad-header")?;
    base(&fx)?;
    let bad = spec_text("approved", &criteria(&[EARS_OK, EARS_OK2]))
        .replace("status: approved", "status: wip")
        .replace("created: 2026-01-01", "created: 2026-13-01   # bad month")
        .replace("id: SPEC-0001", "id: SPEC-0009");
    fx.write("specs/0001-demo/spec.md", &bad)?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(
            &run,
            "specs/0001-demo/spec.md:2: header: `id` must be SPEC-0001"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(
            &run,
            "specs/0001-demo/spec.md:4: header: unknown status `wip`"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(
            &run,
            "specs/0001-demo/spec.md:7: header: `created` must be a YYYY-MM-DD date"
        ),
        "{}",
        run.stdout
    );
    fx.write("specs/0001-demo/spec.md", "no header\n")?;
    let run = fx.run(&["check"])?;
    assert!(
        has_finding(&run, "specs/0001-demo/spec.md:1: header:"),
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-5
#[test]
fn header_with_trailing_comments_and_valid_references_passes() -> io::Result<()> {
    let fx = Fixture::new("header-ok")?;
    base(&fx)?;
    fx.write("docs/decisions/0001-x.md", "---\nid: ADR-0001\nstatus: accepted   # note\ndate: 2026-01-01\ndecision-makers: someone\nspecs: [SPEC-0001]\nscoping-migration: false\nsupersedes: null\n---\n")?;
    let text = spec_text("approved", &criteria(&[EARS_OK, EARS_OK2]))
        .replace("adrs: []", "adrs: [ADR-0001]   # one")
        .replace("tier: T2", "tier: T2   # feature");
    fx.write("specs/0001-demo/spec.md", &text)?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    fx.write(
        "specs/0001-demo/spec.md",
        &text.replace("[ADR-0001]", "[ADR-0007]"),
    )?;
    assert!(has_finding(
        &fx.run(&["check"])?,
        "spec.md:9: header: `adrs` names `ADR-0007`"
    ));
    Ok(())
}

// verifies: SPEC-0002/AC-6
#[test]
fn non_ears_criterion() -> io::Result<()> {
    let fx = Fixture::new("non-ears")?;
    base(&fx)?;
    let items = [
        EARS_OK,
        "- **AC-2** — The tool should work\n  across two lines.",
        "- **AC-2** — THE tool SHALL repeat the number.",
        "- **AC-5** — THE tool SHALL skip numbers.",
    ];
    fx.write(
        "specs/0001-demo/spec.md",
        &spec_text("approved", &criteria(&items)),
    )?;
    fx.write(
        "specs/0001-demo/plan.md",
        &plan_text(&["| AC-1 to AC-5 | t | `a` |"]),
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(
            &run,
            "specs/0001-demo/spec.md:18: ears: AC-2 is not valid EARS"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "spec.md:20: ears: duplicate criterion AC-2"),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(
            &run,
            "spec.md:21: ears: AC-5 is out of sequence: expected AC-4"
        ),
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-7
#[test]
fn orphan_adr() -> io::Result<()> {
    let fx = Fixture::new("orphan-adr")?;
    base(&fx)?;
    let adr = |n: u32, extra: &str, migration: &str| {
        format!(
            "---\nid: ADR-{n:04}\nstatus: accepted\ndate: 2026-01-01\ndecision-makers: someone\nspecs: []\nscoping-migration: {migration}\nsupersedes: null\n---\n\n# ADR-{n:04}\n{extra}\n"
        )
    };
    fx.write(
        "docs/decisions/0001-linked-by-spec.md",
        &adr(1, "", "false"),
    )?;
    fx.write("docs/decisions/0002-mentioned.md", &adr(2, "", "false"))?;
    fx.write(
        "docs/decisions/0003-mentions.md",
        &adr(3, "See ADR-0002.", "false"),
    )?;
    fx.write("docs/decisions/0004-migrated.md", &adr(4, "", "true"))?;
    fx.write("docs/decisions/0005-orphan.md", &adr(5, "", "false"))?;
    fx.write("docs/decisions/_template.md", "---\nid: ADR-NNNN\n---\n")?;
    let text = spec_text("approved", &criteria(&[EARS_OK, EARS_OK2]))
        .replace("adrs: []", "adrs: [ADR-0001, ADR-0003]");
    fx.write("specs/0001-demo/spec.md", &text)?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(
            &run,
            "docs/decisions/0005-orphan.md:1: adr-orphan: ADR-0005"
        ),
        "{}",
        run.stdout
    );
    assert_eq!(
        run.stdout.matches("adr-orphan").count(),
        1,
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-5
#[test]
fn adr_header_is_validated() -> io::Result<()> {
    let fx = Fixture::new("adr-header")?;
    base(&fx)?;
    fx.write("docs/decisions/0001-x.md", "---\nid: ADR-0002\nstatus: maybe\ndate: 2026-01-01\ndecision-makers: someone\nspecs: [SPEC-0099]\nscoping-migration: true\nsupersedes: null\n---\n")?;
    let run = fx.run(&["check"])?;
    assert!(
        has_finding(
            &run,
            "docs/decisions/0001-x.md:2: adr-header: `id` must be ADR-0001"
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "0001-x.md:3: adr-header: unknown status `maybe`"),
        "{}",
        run.stdout
    );
    assert!(
        has_finding(&run, "0001-x.md:6: adr-header: `specs` names `SPEC-0099`"),
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: internal — checks the exit-2 contract for usage errors
#[test]
fn bad_usage_exits_2() -> io::Result<()> {
    let fx = Fixture::new("bad-usage")?;
    for args in [
        &["check", "--strict"][..],
        &["check", "--pr", "e.json"],
        &["check", "--data", "d"],
        &["metrics"],
        &["bogus"],
    ] {
        assert_eq!(fx.run(args)?.code, Some(2), "{args:?}");
    }
    Ok(())
}

// verifies: SPEC-0002/AC-5
#[test]
fn two_folders_with_the_same_number_are_reported() -> io::Result<()> {
    let fx = Fixture::new("duplicate-number")?;
    base(&fx)?;
    fx.write(
        "specs/0001-twin/spec.md",
        &spec_text("draft", &criteria(&[EARS_OK])),
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        has_finding(
            &run,
            "specs/0001-twin/spec.md:1: header: SPEC-0001 is used by two folders, `specs/0001-demo` and `specs/0001-twin`"
        ),
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-6
#[test]
fn shall_colon_with_a_list_and_combined_when_if_are_accepted() -> io::Result<()> {
    let fx = Fixture::new("ears-list")?;
    let items = [
        "- **AC-1** — THE tool SHALL:\n  - do a;\n  - do b.",
        "- **AC-2** — WHEN x, IF y, THEN THE tool SHALL say so.",
    ];
    fx.write(
        "specs/0001-demo/spec.md",
        &spec_text("draft", &criteria(&items)),
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-6
#[test]
fn starred_or_indented_criterion_is_reported_with_its_line() -> io::Result<()> {
    let fx = Fixture::new("ears-starred")?;
    let items = [EARS_OK, "* **AC-2** — THE tool SHALL stay."];
    fx.write(
        "specs/0001-demo/spec.md",
        &spec_text("draft", &criteria(&items)),
    )?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(has_finding(
        &run,
        "ears: a criterion must be a top-level bullet"
    ));
    Ok(())
}
