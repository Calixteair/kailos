//! `kailos msg`: arguments, fallback, exit codes (SPEC-0007/AC-2 to AC-5).

mod common;

use std::ffi::OsString;
use std::io;
use std::process::Command;

use common::{Fixture, kailos, repo_locale};
use kailos::i18n::run::{Env, run_os};
use kailos::i18n::{Lang, is_invisible_char};

const EN: &str = "\
greet = Hello, { $name }!
items = { $n ->
    [one] one item
   *[other] { $n } items
}
only-en = Only in English
needs = Needs { $name }
";

const FR: &str = "\
greet = Bonjour, { $name } !
items = { $n ->
    [one] un élément
   *[other] { $n } éléments
}
needs = Besoin de { $name }
";

/// A locale directory with `en/test.ftl` and `fr/test.ftl`.
fn fixture(name: &str) -> io::Result<Fixture> {
    let fixture = Fixture::new(&format!("msg-{name}"))?;
    fixture.write("en/test.ftl", EN)?;
    fixture.write("fr/test.ftl", FR)?;
    Ok(fixture)
}

fn msg(fixture: &Fixture, lang: Lang, args: &[&str]) -> common::Output {
    let all: Vec<&str> = ["msg"].into_iter().chain(args.iter().copied()).collect();
    kailos(&fixture.dir, lang, &all)
}

// verifies: SPEC-0007/AC-3
#[test]
fn named_arguments_are_substituted_without_bidi_marks() -> io::Result<()> {
    let f = fixture("named")?;
    for (lang, expected) in [
        (Lang::En, "Hello, World!\n"),
        (Lang::Fr, "Bonjour, World !\n"),
    ] {
        let out = msg(&f, lang, &["greet", "-a", "name=World"]);
        assert_eq!((out.code, out.stdout.as_str()), (0, expected));
        // U+2066 to U+2069, U+200E/F, U+061C and the rest of the Cf class.
        assert!(!out.stdout.trim_end().chars().any(is_invisible_char));
    }
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn numbers_select_plural_forms() -> io::Result<()> {
    let f = fixture("plural")?;
    assert_eq!(
        msg(&f, Lang::En, &["items", "-a", "n=1"]).stdout,
        "one item\n"
    );
    assert_eq!(
        msg(&f, Lang::En, &["items", "-a", "n=3"]).stdout,
        "3 items\n"
    );
    assert_eq!(
        msg(&f, Lang::Fr, &["items", "-a", "n=1"]).stdout,
        "un élément\n"
    );
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn control_characters_in_values_are_refused() -> io::Result<()> {
    let f = fixture("control")?;
    for bad in ["a\nb", "a\u{2068}b", "\u{202E}x", "a\u{200B}"] {
        let out = msg(&f, Lang::En, &["greet", "-a", &format!("name={bad}")]);
        assert_eq!(out.code, 2, "{bad:?}");
        assert!(out.stdout.is_empty());
    }
    Ok(())
}

// verifies: SPEC-0007/AC-4
#[test]
fn missing_french_message_falls_back_to_english_exit_0() -> io::Result<()> {
    let f = fixture("fallback")?;
    let out = msg(&f, Lang::Fr, &["only-en"]);
    assert_eq!((out.code, out.stdout.as_str()), (0, "Only in English\n"));
    let by_flag = msg(&f, Lang::En, &["only-en", "--lang", "fr"]);
    assert_eq!(
        (by_flag.code, by_flag.stdout.as_str()),
        (0, "Only in English\n")
    );
    Ok(())
}

// verifies: SPEC-0007/AC-4
#[test]
fn missing_french_directory_falls_back_to_english() -> io::Result<()> {
    let f = Fixture::new("msg-nofr")?;
    f.write("en/test.ftl", EN)?;
    let out = msg(&f, Lang::Fr, &["greet", "-a", "name=Zoe"]);
    assert_eq!((out.code, out.stdout.as_str()), (0, "Hello, Zoe!\n"));
    Ok(())
}

// verifies: SPEC-0007/AC-5
#[test]
fn id_missing_everywhere_prints_the_id_and_exits_4() -> io::Result<()> {
    let f = fixture("unknown")?;
    let out = msg(&f, Lang::Fr, &["no-such-id"]);
    assert_eq!((out.code, out.stdout.as_str()), (4, "no-such-id\n"));
    assert!(!out.stderr.is_empty());
    Ok(())
}

// verifies: SPEC-0007/AC-5
#[test]
fn unreadable_locale_prints_the_id_and_exits_5() -> io::Result<()> {
    let f = Fixture::new("msg-empty-dir")?;
    let out = msg(&f, Lang::En, &["greet"]);
    assert_eq!((out.code, out.stdout.as_str()), (5, "greet\n"));
    f.write("en/bad.ftl", "= broken\n")?;
    assert_eq!(msg(&f, Lang::En, &["greet"]).code, 5);
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn missing_argument_keeps_the_placeholder_and_warns() -> io::Result<()> {
    let f = fixture("missing-arg")?;
    let out = msg(&f, Lang::En, &["needs"]);
    assert_eq!((out.code, out.stdout.as_str()), (0, "Needs {$name}\n"));
    assert!(!out.stderr.is_empty());
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn bad_command_lines_exit_2() -> io::Result<()> {
    let f = fixture("usage")?;
    for args in [
        &[][..],
        &["greet", "-a"][..],
        &["greet", "-a", "novalue"][..],
        &["greet", "other"][..],
        &["--lang", "fr"][..],
        &["greet", "--bogus"][..],
        &["--export", "fr", "--lang", "fr"][..],
        &["--export", "fr", "greet"][..],
    ] {
        assert_eq!(msg(&f, Lang::En, args).code, 2, "{args:?}");
    }
    Ok(())
}

// verifies: SPEC-0007/AC-1
#[test]
fn export_lists_only_live_messages() -> io::Result<()> {
    let f = Fixture::new("msg-export")?;
    let live = "live-b = B { $x }\nlive-a =\n    first \\ line\n    second { $y }\nother = no\n";
    for lang in ["en", "fr"] {
        f.write(&format!("{lang}/live.ftl"), live)?;
    }
    let out = msg(&f, Lang::En, &["--export", "fr"]);
    let expected = "live-a\tfirst \\\\ line\\nsecond {$y}\nlive-b\tB {$x}\n";
    assert_eq!((out.code, out.stdout.as_str()), (0, expected));
    f.write("fr/live.ftl", "live-t = a\tb\n")?;
    assert_eq!(msg(&f, Lang::En, &["--export", "fr"]).code, 5);
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn non_utf8_argument_is_a_usage_error() {
    use std::os::unix::ffi::OsStringExt;
    let args = [OsString::from("msg"), OsString::from_vec(vec![0x66, 0xff])];
    let env = Env {
        locale_dir: repo_locale(),
        lang: Lang::En,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run_os(&args, &env, &mut out, &mut err), 2);
    assert!(out.is_empty() && !err.is_empty());
}

// verifies: SPEC-0007/AC-3
#[test]
fn non_utf8_argument_does_not_panic_the_binary() -> io::Result<()> {
    use std::os::unix::ffi::OsStringExt;
    let out = Command::new(env!("CARGO_BIN_EXE_kailos"))
        .arg("msg")
        .arg(OsString::from_vec(vec![0xff]))
        .output()?;
    assert_eq!(out.status.code(), Some(2));
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn invalid_ids_are_usage_errors() -> io::Result<()> {
    let f = fixture("ids")?;
    for id in ["", "\u{1b}[31m", "a\nb", "1abc", "a b", "a.b", "a\u{200B}"] {
        let out = msg(&f, Lang::En, &[id]);
        assert_eq!((out.code, out.stdout.as_str()), (2, ""), "{id:?}");
    }
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn rendered_invisible_characters_exit_5_with_the_id() -> io::Result<()> {
    let f = fixture("invisible")?;
    f.write(
        "en/bad.ftl",
        "bad = a{ \"\\u200B\" }b\ntab = x{ \"\\u0009\" }y\n",
    )?;
    for id in ["bad", "tab"] {
        let out = msg(&f, Lang::En, &[id]);
        assert_eq!((out.code, out.stdout), (5, format!("{id}\n")));
    }
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn only_canonical_integers_are_numbers() -> io::Result<()> {
    let f = fixture("canonical")?;
    // "+1", "01" and a huge value are text: the `other` branch, never `one`.
    for value in ["+1", "01", "9007199254740993"] {
        let out = msg(&f, Lang::En, &["items", "-a", &format!("n={value}")]);
        assert_eq!(out.stdout, format!("{value} items\n"), "{value}");
    }
    Ok(())
}

// verifies: SPEC-0007/AC-3
#[test]
fn resolver_errors_warn_on_stderr() -> io::Result<()> {
    let f = fixture("resolver")?;
    f.write("en/odd.ftl", "odd = { MISSING($n) } { absent-ref }\n")?;
    let out = msg(&f, Lang::En, &["odd", "-a", "n=1"]);
    assert_eq!(out.code, 0);
    assert!(out.stderr.contains("odd"), "{}", out.stderr);
    Ok(())
}

// verifies: SPEC-0007/AC-5
#[test]
fn odd_entries_in_the_locale_dir_are_skipped_or_refused() -> io::Result<()> {
    let f = fixture("entries")?;
    std::fs::create_dir_all(f.dir.join("en/dir.ftl"))?;
    assert_eq!(msg(&f, Lang::En, &["greet", "-a", "name=A"]).code, 0);
    f.write(
        "en/big.ftl",
        &format!("big = x\n#{}\n", "a".repeat(1 << 20)),
    )?;
    let out = msg(&f, Lang::En, &["greet", "-a", "name=A"]);
    assert_eq!((out.code, out.stdout.as_str()), (5, "greet\n"));
    assert!(
        out.stderr.contains("cli-error-locale-too-large"),
        "{}",
        out.stderr
    );
    Ok(())
}

// verifies: SPEC-0007/AC-5
#[test]
fn locale_errors_name_the_line() -> io::Result<()> {
    let f = fixture("syntax")?;
    f.write("en/bad.ftl", "ok = fine\n\n= broken\n")?;
    let out = msg(&f, Lang::En, &["greet"]);
    assert_eq!(out.code, 5);
    assert!(out.stderr.contains("line=3"), "{}", out.stderr);
    Ok(())
}

// verifies: SPEC-0007/AC-2
#[test]
fn binary_xdg_override_matches_uid() -> io::Result<()> {
    let f = Fixture::new("msg-xdg")?;
    f.write("kailos/locale/en/probe.ftl", "probe = from-xdg\n")?;
    let out = Command::new(env!("CARGO_BIN_EXE_kailos"))
        .args(["msg", "probe"])
        .env("KAILOS_LANG", "en")
        .env("XDG_DATA_HOME", &f.dir)
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if kailos::privilege::is_root() {
        // The XDG directory is ignored: the system one has no `probe` (or does not exist).
        assert!(matches!(out.status.code(), Some(4 | 5)));
        assert_eq!(stdout, "probe\n");
    } else {
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(stdout, "from-xdg\n");
    }
    Ok(())
}
