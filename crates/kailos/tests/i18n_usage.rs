//! Every message the code names exists, and ids are literals (SPEC-0007/AC-7, AC-1).

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use common::Fixture;
use kailos::i18n::{Catalog, Lang, export};

/// Keys of data files whose value is a message id.
const ID_KEYS: [&str; 5] = ["title", "help", "label", "message", "error"];
/// Bash commands that take a message id as first argument.
const BASH_CALLS: [&str; 3] = ["kailos msg", "kmsg", "lmsg"];

/// What a scan found: ids with their place, and ids that are not literals.
#[derive(Default)]
struct Scan {
    ids: Vec<(String, String)>,
    dynamic: Vec<String>,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The repository scan, computed once for all tests.
static REPO_SCAN: LazyLock<Scan> = LazyLock::new(|| scan_tree(&repo_root()));

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn is_literal_id(token: &str) -> bool {
    let mut chars = token.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')
}

/// Rust: `msg("id"` calls (the literal may follow on the next line); `msg(` with anything else is dynamic.
fn scan_rust(root: &Path, path: &Path, scan: &mut Scan) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    // Comment lines are blanked, not removed, so offsets still give line numbers.
    let code: String = text
        .split_inclusive('\n')
        .map(|line| {
            if line.trim_start().starts_with("//") {
                "\n"
            } else {
                line
            }
        })
        .collect();
    for (at, _) in code.match_indices("msg(") {
        let before = &code[..at];
        // `fn msg(` is a definition; `kmsg(` or `my_msg(` is another function.
        if before.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            || before.ends_with("fn ")
        {
            continue;
        }
        let place = format!("{}:{}", rel(root, path), before.matches('\n').count() + 1);
        let literal = code[at + 4..]
            .trim_start()
            .strip_prefix('"')
            .and_then(|rest| rest.split_once('"'));
        match literal {
            Some((id, _)) if is_literal_id(id) => scan.ids.push((id.to_owned(), place)),
            _ => scan.dynamic.push(place),
        }
    }
}

/// Returns the function a Bash line opens (`name() {` or `function name`), if any.
fn function_opened(line: &str) -> Option<String> {
    let line = line.strip_prefix("function ").unwrap_or(line);
    let (name, rest) = line.split_once("()")?;
    let valid = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (valid && rest.trim_start().starts_with('{')).then(|| name.to_owned())
}

/// First argument of a Bash call, skipping `--lang x` and `-a x` pairs.
fn bash_first_arg(rest: &str) -> Option<&str> {
    let mut words = rest.split_whitespace();
    while let Some(word) = words.next() {
        if word == "--lang" || word == "-a" {
            words.next();
        } else if !word.starts_with('-') {
            return Some(word);
        }
    }
    None
}

/// The id in a Bash word: unquoted, cut at the first shell delimiter (`$(kmsg id)`, `kmsg id;`).
fn id_token(word: &str) -> &str {
    let cut = word
        .split([')', ';', '|', '&', '<', '>'])
        .next()
        .unwrap_or("");
    cut.trim_matches(['"', '\''])
}

fn scan_bash(root: &Path, path: &Path, allowed: &BTreeSet<String>, scan: &mut Scan) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let mut function = String::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim_start();
        if line.starts_with('#') {
            continue;
        }
        let opened = function_opened(line);
        if let Some(name) = &opened {
            function.clone_from(name);
        }
        let place = format!("{}:{}", rel(root, path), number + 1);
        for call in BASH_CALLS {
            for (at, _) in line.match_indices(call) {
                let before = line[..at].chars().next_back();
                let rest = &line[at + call.len()..];
                if before.is_some_and(is_word_char) || !rest.starts_with(char::is_whitespace) {
                    continue;
                }
                let Some(word) = bash_first_arg(rest) else {
                    continue;
                };
                let token = id_token(word);
                let wrapper = format!("{}:{function}", rel(root, path));
                if is_literal_id(token) {
                    scan.ids.push((token.to_owned(), place.clone()));
                } else if !allowed.contains(&wrapper) {
                    scan.dynamic.push(place.clone());
                }
            }
        }
        // A function ends on a line starting with `}` (`} >&2` included) or, for a
        // one-line definition, on its own line.
        if line.starts_with('}') || (opened.is_some() && line.trim_end().ends_with('}')) {
            function.clear();
        }
    }
}

fn scan_data_file(root: &Path, path: &Path, scan: &mut Scan) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    for (number, line) in text.lines().enumerate() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !ID_KEYS.contains(&key.trim()) {
            continue;
        }
        let place = format!("{}:{}", rel(root, path), number + 1);
        let id = value.trim().trim_matches(['"', '\'']);
        if is_literal_id(id) {
            scan.ids.push((id.to_owned(), place));
        } else {
            scan.dynamic.push(place);
        }
    }
}

fn is_bash(path: &Path) -> bool {
    if path.extension().is_some_and(|e| e == "sh" || e == "bash") {
        return true;
    }
    let mut first = String::new();
    path.extension().is_none()
        && fs::File::open(path).is_ok_and(|file| BufReader::new(file).read_line(&mut first).is_ok())
        && first.starts_with("#!")
        && first.contains("sh")
}

fn wrappers(root: &Path) -> BTreeSet<String> {
    fs::read_to_string(root.join("tests/i18n/dynamic-wrappers.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn scan_tree(root: &Path) -> Scan {
    let mut scan = Scan::default();
    let allowed = wrappers(root);
    let mut crate_dirs = Vec::new();
    files_under(&root.join("crates"), &mut crate_dirs);
    for path in crate_dirs {
        let in_src = rel(root, &path)
            .split('/')
            .nth(1)
            .is_some_and(|c| c.starts_with("kailos"))
            && rel(root, &path).split('/').nth(2) == Some("src");
        if in_src && path.extension().is_some_and(|e| e == "rs") {
            scan_rust(root, &path, &mut scan);
        }
    }
    for dir in ["installer", "core", "modules"] {
        let mut files = Vec::new();
        files_under(&root.join(dir), &mut files);
        for path in files {
            let ext = path.extension().and_then(|e| e.to_str());
            if dir == "installer" && matches!(ext, Some("q" | "tbl")) {
                scan_data_file(root, &path, &mut scan);
            } else if is_bash(&path) {
                scan_bash(root, &path, &allowed, &mut scan);
            }
        }
    }
    scan
}

fn undefined(
    root: &Path,
    scan: &Scan,
    only_data: bool,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let defined = Catalog::load(&root.join("locale"), Lang::En)?;
    let is_data = |place: &str| place.contains(".q:") || place.contains(".tbl:");
    Ok(scan
        .ids
        .iter()
        .filter(|(id, place)| !defined.has(id) && is_data(place) == only_data)
        .map(|(id, place)| format!("{id} ({place})"))
        .collect())
}

// verifies: SPEC-0007/AC-7
#[test]
fn every_literal_id_is_defined() -> Result<(), Box<dyn std::error::Error>> {
    let missing = undefined(&repo_root(), &REPO_SCAN, false)?;
    assert!(missing.is_empty(), "ids defined in no file: {missing:#?}");
    Ok(())
}

// verifies: SPEC-0007/AC-7
#[test]
fn no_dynamic_ids_outside_listed_wrappers() {
    let dynamic = &REPO_SCAN.dynamic;
    assert!(dynamic.is_empty(), "dynamic message ids: {dynamic:#?}");
}

// verifies: SPEC-0007/AC-7
#[test]
fn data_file_ids_are_defined() -> Result<(), Box<dyn std::error::Error>> {
    let missing = undefined(&repo_root(), &REPO_SCAN, true)?;
    assert!(
        missing.is_empty(),
        "data-file ids defined in no file: {missing:#?}"
    );
    Ok(())
}

// verifies: SPEC-0007/AC-7
#[test]
fn negative_fixture_is_flagged() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new("usage-negative")?;
    fixture.write("locale/en/x.ftl", "x-known = Known\n")?;
    fixture.write(
        "tests/i18n/dynamic-wrappers.txt",
        "installer/steps/a.sh:allowed\ninstaller/steps/a.sh:oneline\n",
    )?;
    fixture.write(
        "installer/steps/a.sh",
        "#!/usr/bin/env bash\nkmsg x-known\nkmsg x-absent\nkmsg \"$id\"\n# kmsg x-comment\nallowed() {\n  kmsg \"$1\"\n} >&2\nkmsg \"$after_block\"\ntitle=\"$(kmsg x-sub-absent)\"\necho \"$(kailos msg x-sub2-absent)\"; kmsg x-semi-absent;\noneline() { kmsg \"$1\"; }\nkmsg \"$after_oneline\"\nkmsg x-known\"$suffix\"\nkmsg x-known'$q'\nkailos msg --lang fr -a n=1 x-late\n",
    )?;
    fixture.write(
        "installer/steps/s.q",
        "title = x-q-absent\nother = x-ignored\nhelp = $var\n",
    )?;
    fixture.write(
        "crates/kailos-x/src/lib.rs",
        "fn f() { i18n::msg(\"x-rust-absent\", &[]); i18n::msg(id, &[]); }\n// msg(\"x-doc\")\nfn g() { say\n    .msg(\n        \"x-method-absent\", &[]); }\n",
    )?;
    let root = fixture.dir.clone();
    let scan = scan_tree(&root);
    let code = undefined(&root, &scan, false)?.join("\n");
    let data = undefined(&root, &scan, true)?.join("\n");
    for id in [
        "x-absent",
        "x-late",
        "x-rust-absent",
        "x-method-absent",
        "x-sub-absent",
        "x-sub2-absent",
        "x-semi-absent",
    ] {
        assert!(code.contains(id), "{id} not in\n{code}");
    }
    assert!(!code.contains("x-known") && !code.contains("x-comment") && !code.contains("x-doc"));
    assert!(
        data.contains("x-q-absent") && !data.contains("x-ignored"),
        "{data}"
    );
    let dynamic = &scan.dynamic;
    let flagged = |place: &str| dynamic.iter().any(|d| d.ends_with(place));
    // Line 4 and the two after the wrappers; the wrappers' own bodies (7, 12) are allowed.
    for place in [
        "a.sh:4", "a.sh:9", "a.sh:13", "a.sh:14", "a.sh:15", "lib.rs:1", "s.q:3",
    ] {
        assert!(flagged(place), "{place} not flagged in {dynamic:?}");
    }
    for place in ["a.sh:7", "a.sh:12"] {
        assert!(!flagged(place), "{place} flagged in {dynamic:?}");
    }
    Ok(())
}

// verifies: SPEC-0007/AC-1
#[test]
fn launcher_messages_equal_the_ftl_files() -> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    if !root.join("installer/live").is_dir() {
        // Skipped until SPEC-0009 adds the launcher; its tasks must not merge without it.
        return Ok(());
    }
    for (lang, code) in [(Lang::En, "en"), (Lang::Fr, "fr")] {
        let expected = export::export(&root.join("locale"), lang)?;
        let committed =
            fs::read_to_string(root.join(format!("installer/live/messages.{code}.tsv")))?;
        assert_eq!(
            committed, expected,
            "installer/live/messages.{code}.tsv is out of date"
        );
    }
    Ok(())
}
