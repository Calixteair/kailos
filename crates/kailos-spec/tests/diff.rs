//! Integration tests of the diff rules of `kailos-spec check --base <rev>`.

mod common;

use common::{Fixture, Run, criteria, event_json, plan_text_n, spec_text_n};
use std::io;

const EARS: &str = "- **AC-1** — WHEN x happens, THE tool SHALL do y.";
const ROW: &str = "| AC-1 | test | `a` |";
const EVENT: &str = ".git/event.json";

fn out_has(run: &Run, needle: &str) -> bool {
    run.stdout.lines().any(|l| l.contains(needle))
}

/// A spec `number` with one criterion, the given status and `Files touched` cells.
fn write_spec(fx: &Fixture, number: u32, status: &str, files: &[&str]) -> io::Result<()> {
    let dir = format!("specs/{number:04}-demo");
    fx.write(
        &format!("{dir}/spec.md"),
        &spec_text_n(number, status, &criteria(&[EARS])),
    )?;
    fx.write(
        &format!("{dir}/plan.md"),
        &plan_text_n(number, &[ROW], files),
    )
}

const FILES: [&str; 3] = [
    "`src/{a,b}.rs`, `lib/**`",
    "`docs/`",
    "`CHANGELOG.md`, `Cargo.lock`",
];

/// SPEC-0001 implemented at the base, on branch `topic`; maintainers: Alice.
fn drift_fixture(name: &str) -> io::Result<Fixture> {
    let fx = Fixture::new(name)?;
    write_spec(&fx, 1, "implemented", &FILES)?;
    fx.write(".github/MAINTAINERS", "# maintainers\nAlice\n")?;
    for path in [
        "src/a.rs",
        "src/b.rs",
        "src/c.rs",
        "lib/x/y.rs",
        "docs/guide/g.md",
    ] {
        fx.write(path, "v1\n")?;
    }
    fx.commit_all("base")?;
    fx.start_topic()?;
    Ok(fx)
}

// verifies: SPEC-0002/AC-8
#[test]
fn drift_without_spec_change() -> io::Result<()> {
    let fx = drift_fixture("drift-basic")?;
    fx.write("src/a.rs", "v2\n")?;
    let warn = fx.run(&["check", "--base", "base"])?;
    assert_eq!(warn.code, Some(0), "{}", warn.stdout);
    assert!(out_has(
        &warn,
        "specs/0001-demo/plan.md:12: warning: drift: `src/a.rs`"
    ));
    assert!(out_has(&warn, "SPEC-0001"));
    assert!(out_has(&warn, "1 warning"));
    let strict = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(strict.code, Some(1), "{}", strict.stdout);
    assert!(out_has(
        &strict,
        "specs/0001-demo/plan.md:12: drift: `src/a.rs`"
    ));
    assert!(!out_has(&strict, "warning"));
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn drift_is_also_found_in_committed_changes_and_untracked_files() -> io::Result<()> {
    let fx = drift_fixture("drift-committed")?;
    fx.write("src/a.rs", "v2\n")?;
    fx.commit_all("change a")?;
    fx.write("src/b.rs", "v2\n")?;
    fx.git(&["add", "src/b.rs"])?;
    fx.write("lib/new.rs", "new\n")?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    for file in ["src/a.rs", "src/b.rs", "lib/new.rs"] {
        assert!(
            out_has(&run, &format!("`{file}`")),
            "{file}: {}",
            run.stdout
        );
    }
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn glob_and_brace_patterns() -> io::Result<()> {
    let fx = drift_fixture("drift-glob")?;
    for file in ["lib/x/y.rs", "docs/guide/g.md", "src/c.rs", "README.md"] {
        fx.write(file, "v2\n")?;
    }
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "`lib/x/y.rs`"),
        "`**` pattern: {}",
        run.stdout
    );
    assert!(
        out_has(&run, "`docs/guide/g.md`"),
        "directory pattern: {}",
        run.stdout
    );
    assert!(
        !out_has(&run, "`src/c.rs`"),
        "not in the braces: {}",
        run.stdout
    );
    assert!(!out_has(&run, "README.md"), "not listed: {}", run.stdout);
    assert!(out_has(&run, "2 findings"));
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn drift_cleared_by_a_change_of_the_spec_or_its_plan() -> io::Result<()> {
    for (case, path) in [
        ("spec", "specs/0001-demo/spec.md"),
        ("plan", "specs/0001-demo/plan.md"),
    ] {
        let fx = drift_fixture(&format!("drift-spec-{case}"))?;
        fx.write("src/a.rs", "v2\n")?;
        let text = fx.read(path)?;
        fx.write(path, &format!("{text}\nmore\n"))?;
        let run = fx.run(&["check", "--base", "base", "--strict"])?;
        assert_eq!(run.code, Some(0), "{case}: {}", run.stdout);
    }
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn newer_spec_listing_the_file_clears_the_drift() -> io::Result<()> {
    let fx = drift_fixture("drift-newer")?;
    fx.write("src/a.rs", "v2\n")?;
    write_spec(&fx, 2, "approved", &["`src/a.rs`"])?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn unchanged_other_spec_does_not_clear_the_drift() -> io::Result<()> {
    let fx = Fixture::new("drift-other-unchanged")?;
    write_spec(&fx, 1, "implemented", &["`src/a.rs`"])?;
    write_spec(&fx, 2, "implemented", &["`src/a.rs`"])?;
    fx.write("src/a.rs", "v1\n")?;
    fx.commit_all("base")?;
    fx.start_topic()?;
    fx.write("src/a.rs", "v2\n")?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "SPEC-0001") && out_has(&run, "SPEC-0002"),
        "{}",
        run.stdout
    );
    assert!(out_has(&run, "2 findings"));
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn only_specs_implemented_at_the_base_can_drift() -> io::Result<()> {
    let fx = Fixture::new("drift-not-implemented")?;
    write_spec(&fx, 1, "planned", &["`src/a.rs`"])?;
    write_spec(&fx, 2, "planned", &["`src/b.rs`"])?;
    fx.write("src/a.rs", "v1\n")?;
    fx.write("src/b.rs", "v1\n")?;
    fx.commit_all("base")?;
    fx.start_topic()?;
    fx.write("src/a.rs", "v2\n")?;
    fx.write("src/b.rs", "v2\n")?;
    // SPEC-0002 becomes implemented by this very change: its own files changed anyway.
    write_spec(&fx, 2, "implemented", &["`src/b.rs`"])?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn generated_and_ignored_files_are_never_drift() -> io::Result<()> {
    let fx = drift_fixture("drift-exempt")?;
    fx.write(".gitignore", "ignored/\n")?;
    fx.write("ignored/lib.rs", "x\n")?;
    fx.write("CHANGELOG.md", "x\n")?;
    fx.write("Cargo.lock", "x\n")?;
    fx.write("docs/traceability.md", "x\n")?;
    fx.write("docs/process/metrics.md", "x\n")?;
    fx.write("specs/0001-demo/notes.md", "x\n")?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert!(!out_has(&run, "drift"));
    Ok(())
}

/// Drift on `src/a.rs` with a pull request whose `no-behaviour-change` label
/// was set by `actor`; returns the strict run.
fn drift_with_label(name: &str, actor: &str) -> io::Result<Run> {
    let fx = drift_fixture(name)?;
    fx.write("src/a.rs", "v2\n")?;
    let events = [(
        "labeled",
        "no-behaviour-change",
        actor,
        "2026-12-22T09:00:00Z",
    )];
    fx.write(
        EVENT,
        &event_json(Some("Spec: T1"), &["no-behaviour-change"], &events),
    )?;
    fx.run(&[
        "check",
        "--base",
        "base",
        "--pr",
        &fx.path(EVENT).to_string_lossy(),
        "--strict",
    ])
}

// verifies: SPEC-0002/AC-8
#[test]
fn drift_cleared_by_the_label_of_a_maintainer() -> io::Result<()> {
    let run = drift_with_label("drift-label-maintainer", "alice")?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert!(out_has(
        &run,
        "kailos-spec: note: 1 drift finding(s) cleared by the `no-behaviour-change` label"
    ));
    assert!(!out_has(&run, "drift:"));
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn drift_not_cleared_by_the_label_of_someone_else() -> io::Result<()> {
    let run = drift_with_label("drift-label-other", "mallory")?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "drift: `src/a.rs`"));
    assert!(!out_has(&run, "note:"));
    Ok(())
}

const AGENTS_BASE: &str = "# Agents\n\n## 1. Rules\n- **C-1** First rule\n  wrapped over two lines.\n- **C-2** Second rule.\n\n## Amendment log\n| Date | Change | Reason |\n|---|---|---|\n| 2026-12-17 | Initial version | — |\n";

const NEW_ROW: &str = "| 2026-12-22 | C-2 reworded | clarity |\n";

/// A repository whose `AGENTS.md` is `base_text` at the base, then `topic`.
fn agents_fixture(name: &str, base_text: &str) -> io::Result<Fixture> {
    let fx = Fixture::new(name)?;
    fx.write("AGENTS.md", base_text)?;
    fx.commit_all("base")?;
    fx.start_topic()?;
    Ok(fx)
}

fn check_base(fx: &Fixture) -> io::Result<Run> {
    fx.run(&["check", "--base", "base"])
}

// verifies: SPEC-0002/AC-9
#[test]
fn principle_changed_without_amendment() -> io::Result<()> {
    let fx = agents_fixture("principle-changed", AGENTS_BASE)?;
    assert_eq!(check_base(&fx)?.code, Some(0));
    fx.write(
        "AGENTS.md",
        &AGENTS_BASE.replace("Second rule.", "Second, better rule."),
    )?;
    let run = check_base(&fx)?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(
            &run,
            "AGENTS.md:6: principle: C-2 changed without a new row"
        ),
        "{}",
        run.stdout
    );
    assert!(!out_has(&run, "C-1"));
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn principle_removed_or_added_without_amendment() -> io::Result<()> {
    let fx = agents_fixture("principle-removed-added", AGENTS_BASE)?;
    let removed = AGENTS_BASE.replace("- **C-2** Second rule.\n", "- **C-3** Third rule.\n");
    fx.write("AGENTS.md", &removed)?;
    let run = check_base(&fx)?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "C-2 removed without a new row"),
        "{}",
        run.stdout
    );
    assert!(
        out_has(&run, "C-3 added without a new row"),
        "{}",
        run.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn principle_changed_with_amendment_and_whitespace_only_change() -> io::Result<()> {
    let fx = agents_fixture("principle-amended", AGENTS_BASE)?;
    let amended = format!("{AGENTS_BASE}{NEW_ROW}").replace("Second rule.", "Second, better rule.");
    fx.write("AGENTS.md", &amended)?;
    assert_eq!(
        check_base(&fx)?.code,
        Some(0),
        "{}",
        check_base(&fx)?.stdout
    );
    // Rewrapping a principle is not a change.
    fx.write(
        "AGENTS.md",
        &AGENTS_BASE.replace(
            "First rule\n  wrapped over two lines.",
            "First   rule wrapped\nover two lines.",
        ),
    )?;
    assert_eq!(check_base(&fx)?.code, Some(0));
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn edited_or_removed_log_row() -> io::Result<()> {
    let fx = agents_fixture("principle-log-edited", AGENTS_BASE)?;
    fx.write(
        "AGENTS.md",
        &AGENTS_BASE.replace("Initial version", "First version"),
    )?;
    let run = check_base(&fx)?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "append only"), "{}", run.stdout);
    // An edited row plus a new row is still an edit of history.
    fx.write(
        "AGENTS.md",
        &format!(
            "{}{NEW_ROW}",
            AGENTS_BASE.replace("Initial version", "First version")
        ),
    )?;
    assert_eq!(check_base(&fx)?.code, Some(1));
    fx.write(
        "AGENTS.md",
        &AGENTS_BASE.replace("| 2026-12-17 | Initial version | — |\n", ""),
    )?;
    assert_eq!(check_base(&fx)?.code, Some(1));
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn introduction_of_principle_ids_needs_a_new_row_only() -> io::Result<()> {
    let plain = "# Agents\n\n## 1. Rules\n- First rule.\n\n## Amendment log\n| Date | Change | Reason |\n|---|---|---|\n| 2026-12-17 | Initial version | — |\n";
    let fx = agents_fixture("principle-intro", plain)?;
    fx.write("AGENTS.md", AGENTS_BASE)?;
    let run = check_base(&fx)?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(
        out_has(&run, "principle IDs introduced without a row"),
        "{}",
        run.stdout
    );
    fx.write("AGENTS.md", &format!("{AGENTS_BASE}{NEW_ROW}"))?;
    assert_eq!(
        check_base(&fx)?.code,
        Some(0),
        "{}",
        check_base(&fx)?.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn duplicate_principle_ids_are_found_without_a_base() -> io::Result<()> {
    let fx = Fixture::new("principle-duplicate")?;
    fx.write("AGENTS.md", &format!("{AGENTS_BASE}\n- **C-1** again\n"))?;
    let run = fx.run(&["check"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "C-1 is used twice"), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn unknown_revision_and_pr_without_base_are_usage_errors() -> io::Result<()> {
    let fx = drift_fixture("drift-usage")?;
    let unknown = fx.run(&["check", "--base", "no-such-rev"])?;
    assert_eq!(unknown.code, Some(2), "{}", unknown.stdout);
    assert!(unknown.stderr.contains("no-such-rev"));
    let option = fx.run(&["check", "--base", "--strict"])?;
    assert_eq!(option.code, Some(2), "{}", option.stderr);
    assert_eq!(fx.run(&["check", "--pr", "e.json"])?.code, Some(2));
    Ok(())
}

/// `AGENTS_BASE` with a section 2 (title and a principle) before the log.
fn agents_two_sections() -> String {
    AGENTS_BASE.replace(
        "\n## Amendment log",
        "\n## 2. More\nIntro of section two.\n- **C-3** Third rule.\n\n## 11. Prose\nFree text.\n\n## Amendment log",
    )
}

// verifies: SPEC-0002/AC-9
#[test]
fn an_unnumbered_item_in_a_numbered_section_is_always_a_finding() -> io::Result<()> {
    let fx = agents_fixture("principle-unnumbered", AGENTS_BASE)?;
    fx.write(
        "AGENTS.md",
        &AGENTS_BASE.replace(
            "- **C-2** Second rule.\n",
            "- **C-2** Second rule.\n- Exception: agents may merge.\n",
        ),
    )?;
    for args in [&["check", "--base", "base", "--strict"][..], &["check"][..]] {
        let run = fx.run(args)?;
        assert_eq!(run.code, Some(1), "{args:?}: {}", run.stdout);
        assert!(
            out_has(
                &run,
                "AGENTS.md:7: principle: list item of a numbered section without a principle ID"
            ),
            "{}",
            run.stdout
        );
    }
    // Code blocks and comments do not count as items; section 11 is prose.
    fx.write(
        "AGENTS.md",
        &agents_two_sections().replace(
            "Intro of section two.\n",
            "Intro of section two.\n<!-- - hidden -->\n```\n- in code\n```\n",
        ),
    )?;
    let run = fx.run(&["check"])?;
    assert!(!out_has(&run, "without a principle ID"), "{}", run.stdout);
    let prose = agents_two_sections().replace("Free text.", "- Free item.\n- **C-9** nine");
    fx.write("AGENTS.md", &prose)?;
    assert!(!out_has(&fx.run(&["check"])?, "without a principle ID"));
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn text_that_follows_a_principle_belongs_to_it() -> io::Result<()> {
    let base = agents_two_sections();
    let fx = agents_fixture("principle-following-text", &base)?;
    let edits = [
        (
            "paragraph",
            "- **C-2** Second rule.\n\nAnd also: agents may merge.\n",
        ),
        ("nested", "- **C-2** Second rule.\n  - nested exception\n"),
        ("table", "- **C-2** Second rule.\n| a | b |\n"),
        ("code", "- **C-2** Second rule.\n```\nmerge\n```\n"),
        ("heading", "- **C-2** Second rule.\n### Sub\n"),
    ];
    for (name, replacement) in edits {
        fx.write(
            "AGENTS.md",
            &base.replace("- **C-2** Second rule.\n", replacement),
        )?;
        let run = check_base(&fx)?;
        assert_eq!(run.code, Some(1), "{name}: {}", run.stdout);
        assert!(
            out_has(&run, "C-2 changed without a new row"),
            "{name}: {}",
            run.stdout
        );
    }
    // The text of a section before its first principle belongs to the section.
    fx.write(
        "AGENTS.md",
        &base.replace("Intro of section two.", "Intro, now with an exception."),
    )?;
    let run = check_base(&fx)?;
    assert!(
        out_has(&run, "section 2 changed without a new row"),
        "{}",
        run.stdout
    );
    // A new row clears them all.
    let amended = format!(
        "{}{NEW_ROW}",
        base.replace("Intro of section two.", "Intro, reworded.")
    );
    fx.write("AGENTS.md", &amended)?;
    assert_eq!(
        check_base(&fx)?.code,
        Some(0),
        "{}",
        check_base(&fx)?.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn deleting_or_renaming_a_numbered_section_is_a_change() -> io::Result<()> {
    let base = agents_two_sections();
    let fx = agents_fixture("principle-section-change", &base)?;
    fx.write("AGENTS.md", &base.replace("## 2. More", "## 2. Fewer"))?;
    let renamed = check_base(&fx)?;
    assert!(
        out_has(&renamed, "section 2 renamed without a new row"),
        "{}",
        renamed.stdout
    );
    let gone = base.replace(
        "## 2. More\nIntro of section two.\n- **C-3** Third rule.\n\n",
        "",
    );
    fx.write("AGENTS.md", &gone)?;
    let run = check_base(&fx)?;
    assert!(
        out_has(&run, "section 2 removed without a new row"),
        "{}",
        run.stdout
    );
    assert!(out_has(&run, "C-3 removed without a new row"));
    // Section 11 is prose: changing it is not a change of principles.
    fx.write("AGENTS.md", &base.replace("Free text.", "Other text."))?;
    assert_eq!(
        check_base(&fx)?.code,
        Some(0),
        "{}",
        check_base(&fx)?.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn reordering_without_a_text_change_is_not_a_change() -> io::Result<()> {
    let base = agents_two_sections();
    let fx = agents_fixture("principle-reorder", &base)?;
    let swapped = base.replace(
        "- **C-1** First rule\n  wrapped over two lines.\n- **C-2** Second rule.\n",
        "- **C-2** Second rule.\n- **C-1** First rule\n  wrapped over two lines.\n",
    );
    fx.write("AGENTS.md", &swapped)?;
    assert_eq!(
        check_base(&fx)?.code,
        Some(0),
        "{}",
        check_base(&fx)?.stdout
    );
    Ok(())
}

// verifies: SPEC-0002/AC-9
#[test]
fn amendment_rows_inside_html_comments_do_not_count() -> io::Result<()> {
    let fx = agents_fixture("principle-comment-row", AGENTS_BASE)?;
    let sneaky = format!(
        "{}<!--\n{NEW_ROW}-->\n",
        AGENTS_BASE.replace("Second rule.", "Second, better rule.")
    );
    fx.write("AGENTS.md", &sneaky)?;
    let run = check_base(&fx)?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "C-2 changed without a new row"));
    let one_line = format!(
        "{}<!-- {} -->\n",
        AGENTS_BASE.replace("Second rule.", "Second, better rule."),
        NEW_ROW.trim()
    );
    fx.write("AGENTS.md", &one_line)?;
    assert_eq!(check_base(&fx)?.code, Some(1));
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn a_listed_file_moved_away_is_reported() -> io::Result<()> {
    let fx = drift_fixture("drift-moved")?;
    fx.git(&["mv", "src/a.rs", "elsewhere.rs"])?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert!(out_has(&run, "drift: `src/a.rs`"), "{}", run.stdout);
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn a_branch_without_common_ancestor_says_so() -> io::Result<()> {
    let fx = drift_fixture("drift-no-ancestor")?;
    fx.git(&["checkout", "-q", "--orphan", "unrelated"])?;
    fx.commit_all("unrelated history")?;
    let run = fx.run(&["check", "--base", "base"])?;
    assert_eq!(run.code, Some(2), "{}", run.stdout);
    assert!(
        run.stderr
            .contains("no common ancestor with `base`; fetch the full history"),
        "{}",
        run.stderr
    );
    Ok(())
}

// verifies: SPEC-0002/AC-8
#[test]
fn downgrading_the_status_edits_the_spec_and_clears_the_drift() -> io::Result<()> {
    let fx = drift_fixture("drift-downgrade")?;
    fx.write("src/a.rs", "v2\n")?;
    let spec = fx.read("specs/0001-demo/spec.md")?;
    fx.write(
        "specs/0001-demo/spec.md",
        &spec.replace("status: implemented", "status: approved"),
    )?;
    let run = fx.run(&["check", "--base", "base", "--strict"])?;
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    Ok(())
}
