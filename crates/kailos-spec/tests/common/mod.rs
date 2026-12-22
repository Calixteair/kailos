//! Fixture repositories built in a temporary directory, and the tool runner.

#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A throwaway git repository under the target directory, removed on drop.
pub struct Fixture {
    root: PathBuf,
}

/// Exit code and output of one `kailos-spec` run.
pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Fixture {
    /// Create an empty repository named after the test (names are unique per test).
    pub fn new(name: &str) -> io::Result<Self> {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fx-{name}"));
        if root.exists() {
            fs::remove_dir_all(&root)?;
        }
        fs::create_dir_all(&root)?;
        let fx = Self { root };
        fx.git(&["init", "-q", "-b", "main"])?;
        Ok(fx)
    }

    /// Absolute path of a repository-relative path.
    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// Run git in the repository, independent of the user's configuration
    /// (fixed identity, no signing, no hooks); returns its standard output.
    pub fn git(&self, args: &[&str]) -> io::Result<String> {
        let output = isolated_git(&self.root).args(args).output()?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Stage everything and commit.
    pub fn commit_all(&self, message: &str) -> io::Result<()> {
        self.git(&["add", "-A"])?;
        self.git(&[
            "commit",
            "-q",
            "--allow-empty",
            "--no-verify",
            "-m",
            message,
        ])?;
        Ok(())
    }

    /// Mark the current commit as the base of a pull request: branch `base`,
    /// then switch to a new branch `topic`.
    pub fn start_topic(&self) -> io::Result<()> {
        self.git(&["branch", "base"])?;
        self.git(&["checkout", "-q", "-b", "topic"])?;
        Ok(())
    }

    /// Write a file (parent directories are created).
    pub fn write(&self, path: &str, content: &str) -> io::Result<()> {
        let full = self.root.join(path);
        if let Some(dir) = full.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(full, content)
    }

    /// Read a file of the repository.
    pub fn read(&self, path: &str) -> io::Result<String> {
        fs::read_to_string(self.root.join(path))
    }

    /// Whether a path exists.
    pub fn exists(&self, path: &str) -> bool {
        self.root.join(path).exists()
    }

    /// Run `kailos-spec --root <fixture> <args>`.
    pub fn run(&self, args: &[&str]) -> io::Result<Run> {
        let output: Output = Command::new(env!("CARGO_BIN_EXE_kailos-spec"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .arg("--root")
            .arg(&self.root)
            .args(args)
            .output()?;
        Ok(Run {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    /// Write the three template files (copied from the shape of `specs/_template/`).
    pub fn write_templates(&self) -> io::Result<()> {
        self.write("specs/_template/spec.md", TEMPLATE_SPEC)?;
        self.write("specs/_template/plan.md", TEMPLATE_PLAN)?;
        self.write("specs/_template/tasks.md", TEMPLATE_TASKS)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Best effort: a leftover directory is removed by the next run of the same test.
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// `git -C <root>` without the user's or the system's configuration, with a
/// fixed identity, no signing and no hooks.
fn isolated_git(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ]);
    cmd
}

/// A valid spec header plus the given body (SPEC-0001).
pub fn spec_text(status: &str, body: &str) -> String {
    spec_text_n(1, status, body)
}

/// A valid spec header plus the given body, for SPEC-`number`.
pub fn spec_text_n(number: u32, status: &str, body: &str) -> String {
    format!(
        "---\nid: SPEC-{number:04}\ntitle: Demo\nstatus: {status}\ntier: T2\nauthor: someone\ncreated: 2026-01-01\nupdated: 2026-01-02\nadrs: []\nsupersedes: null\nsuperseded_by: null\n---\n\n# SPEC-{number:04} — Demo\n\n{body}"
    )
}

/// A criteria section with the given items.
pub fn criteria(items: &[&str]) -> String {
    format!(
        "## Acceptance criteria\n{}\n\n## Open questions\nnone\n",
        items.join("\n")
    )
}

/// A plan with the given verification rows.
pub fn plan_text(rows: &[&str]) -> String {
    plan_text_n(1, rows, &[])
}

/// A plan for SPEC-`number` with verification rows and a `Files touched` table
/// whose rows are the given first cells (written as is, e.g. "`a.rs`, `b/`").
pub fn plan_text_n(number: u32, rows: &[&str], files: &[&str]) -> String {
    let table: String = files
        .iter()
        .map(|f| format!("| {f} | edit | |\n"))
        .collect();
    format!(
        "---\nspec: SPEC-{number:04}\nstatus: approved\nupdated: 2026-01-02\n---\n\n# Plan\n\n## Files touched\n| Path | Change | Notes |\n|---|---|---|\n{table}\n## Verification\n| Criterion | Kind | Verification |\n|---|---|---|\n{}\n",
        rows.join("\n")
    )
}

/// The `event.json` of a pull request. `events` are
/// `(event, label, actor, created_at)`; `body` may be absent (`null`).
pub fn event_json(
    body: Option<&str>,
    labels: &[&str],
    events: &[(&str, &str, &str, &str)],
) -> String {
    let label_events: Vec<serde_json::Value> = events
        .iter()
        .map(|(event, label, actor, at)| {
            serde_json::json!({"event": event, "label": label, "actor": actor, "created_at": at})
        })
        .collect();
    serde_json::json!({"number": 5, "body": body, "labels": labels, "label_events": label_events})
        .to_string()
}

const TEMPLATE_SPEC: &str = "---\nid: SPEC-NNNN\ntitle: Short imperative title\nstatus: draft        # draft | clarified | approved\ntier: T2             # T2 = feature or module\nauthor: <github-handle>\ncreated: YYYY-MM-DD\nupdated: YYYY-MM-DD\nadrs: []             # e.g. [ADR-0003]\nsupersedes: null     # SPEC-NNNN or null\nsuperseded_by: null\n---\n\n# SPEC-NNNN — Title\n\n## Acceptance criteria\n<!--\nPatterns: Ubiquitous : THE <component> SHALL <response>.\n- **AC-9** — placeholder inside a comment\n-->\n- **AC-1** — WHEN …, THE … SHALL …\n- **AC-2** — IF …, THEN THE … SHALL …\n\n## Open questions\n| # | Question | Answer |\n|---|---|---|\n| Q1 | … | |\n";

const TEMPLATE_PLAN: &str = "---\nspec: SPEC-NNNN\nstatus: draft        # draft | approved\nupdated: YYYY-MM-DD\n---\n\n# Plan — SPEC-NNNN\n\n## Verification\n<!-- One row per criterion. -->\n| Criterion | Kind | Verification |\n|---|---|---|\n| AC-1 | unit test | `crates/x/src/lib.rs::tests::name` |\n| AC-2 | VM scenario | `kailos-lab run` |\n| AC-3 | bench | `kailos bench name` |\n";

const TEMPLATE_TASKS: &str =
    "---\nspec: SPEC-NNNN\nupdated: YYYY-MM-DD\n---\n\n# Tasks — SPEC-NNNN\n";
