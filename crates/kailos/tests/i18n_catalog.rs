//! The English and French message files stay in step (SPEC-0007/AC-6, AC-1).

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::LazyLock;

use common::{Fixture, repo_locale};
use fluent_syntax::ast::{
    CallArguments, Entry, Expression, InlineExpression, Message, Pattern, PatternElement,
};
use kailos::i18n::{
    ArgValue, Catalog, CatalogError, Lang, export, is_invisible_char, read_sources,
};

/// One message: its file and the variables it uses.
struct Def {
    file: String,
    vars: BTreeSet<String>,
}

/// Messages by identifier, plus the problems found while reading (duplicates, prefix, characters).
#[derive(Default)]
struct Side {
    messages: BTreeMap<String, Def>,
    problems: Vec<String>,
}

fn inline_vars(expr: &InlineExpression<&str>, vars: &mut BTreeSet<String>) {
    match expr {
        InlineExpression::VariableReference { id } => {
            vars.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => call_vars(arguments, vars),
        InlineExpression::TermReference {
            arguments: Some(arguments),
            ..
        } => call_vars(arguments, vars),
        InlineExpression::Placeable { expression } => expr_vars(expression, vars),
        _ => {}
    }
}

fn call_vars(args: &CallArguments<&str>, vars: &mut BTreeSet<String>) {
    for positional in &args.positional {
        inline_vars(positional, vars);
    }
    for named in &args.named {
        inline_vars(&named.value, vars);
    }
}

fn expr_vars(expr: &Expression<&str>, vars: &mut BTreeSet<String>) {
    match expr {
        Expression::Inline(inline) => inline_vars(inline, vars),
        Expression::Select { selector, variants } => {
            inline_vars(selector, vars);
            for variant in variants {
                pattern_vars(&variant.value, vars);
            }
        }
    }
}

fn pattern_vars(pattern: &Pattern<&str>, vars: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            expr_vars(expression, vars);
        }
    }
}

/// Variables of a message, attributes included.
fn message_vars(message: &Message<&str>) -> BTreeSet<String> {
    let mut vars = BTreeSet::new();
    let patterns = message
        .value
        .iter()
        .chain(message.attributes.iter().map(|attribute| &attribute.value));
    for pattern in patterns {
        pattern_vars(pattern, &mut vars);
    }
    vars
}

fn read_file(lang: &mut Side, path: &Path, source: &str) {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let stem = path
        .file_stem()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    if source.chars().any(|c| c != '\n' && is_invisible_char(c)) {
        lang.problems
            .push(format!("{name}: contains a control or format character"));
    }
    let resource = fluent_syntax::parser::parse(source).unwrap_or_else(|(resource, _)| {
        lang.problems.push(format!("{name}: syntax error"));
        resource
    });
    for entry in &resource.body {
        let Entry::Message(message) = entry else {
            continue;
        };
        let id = message.id.name;
        if !id.starts_with(&format!("{stem}-")) {
            lang.problems
                .push(format!("{id}: prefix is not the file stem {stem}-"));
        }
        let def = Def {
            file: name.clone(),
            vars: message_vars(message),
        };
        if lang.messages.insert(id.to_owned(), def).is_some() {
            lang.problems.push(format!("{id}: defined twice"));
        }
    }
}

fn read_lang(dir: &Path) -> Result<Side, CatalogError> {
    let mut lang = Side::default();
    for (path, source) in read_sources(dir)? {
        read_file(&mut lang, &path, &source);
    }
    Ok(lang)
}

/// Every problem between the `en` and `fr` directories of `locale`, naming the ids.
///
/// The live launcher rule (placeables only) is the one of `export`, run for both languages.
fn parity_problems(locale: &Path) -> Result<Vec<String>, CatalogError> {
    let (en, fr) = (
        read_lang(&locale.join("en"))?,
        read_lang(&locale.join("fr"))?,
    );
    let mut problems: Vec<String> = Vec::new();
    for (label, side, lang) in [("en", &en, Lang::En), ("fr", &fr, Lang::Fr)] {
        problems.extend(side.problems.iter().map(|p| format!("{label}: {p}")));
        if let Err(error) = export::export(locale, lang) {
            problems.push(format!("{label}: {error}"));
        }
    }
    problems.extend(render_problems(
        locale,
        &[("en", &en, Lang::En), ("fr", &fr, Lang::Fr)],
    ));
    for (id, def) in &en.messages {
        match fr.messages.get(id) {
            None => problems.push(format!("{id}: missing in fr ({})", def.file)),
            Some(other) if other.vars != def.vars => {
                problems.push(format!(
                    "{id}: variables differ, en {:?} vs fr {:?}",
                    def.vars, other.vars
                ));
            }
            Some(_) => {}
        }
    }
    for (id, def) in &fr.messages {
        if !en.messages.contains_key(id) {
            problems.push(format!("{id}: missing in en ({})", def.file));
        }
    }
    Ok(problems)
}

/// Renders every message with dummy arguments: unresolved references or functions, missing
/// arguments and control or format characters in the output (escapes in literals included).
fn render_problems(locale: &Path, sides: &[(&str, &Side, Lang)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (label, side, lang) in sides {
        let catalog = match Catalog::load(locale, *lang) {
            Ok(catalog) => catalog,
            Err(error) => {
                problems.push(format!("{label}: cannot render, {error}"));
                continue;
            }
        };
        for (id, def) in &side.messages {
            let args: Vec<(&str, ArgValue)> = def
                .vars
                .iter()
                .map(|name| (name.as_str(), ArgValue::Num(1)))
                .collect();
            let Some(rendered) = catalog.render(id, &args) else {
                continue;
            };
            if !rendered.problems.is_empty() || !rendered.missing_args.is_empty() {
                problems.push(format!(
                    "{label}: {id}: does not resolve: {:?}",
                    rendered.problems
                ));
            }
            if rendered
                .text
                .chars()
                .any(|c| c != '\n' && is_invisible_char(c))
            {
                problems.push(format!(
                    "{label}: {id}: renders a control or format character"
                ));
            }
        }
    }
    problems
}

/// Problems of the repository's own files, computed once for all tests.
static REPO_PROBLEMS: LazyLock<Result<Vec<String>, String>> =
    LazyLock::new(|| parity_problems(&repo_locale()).map_err(|e| e.to_string()));

fn repo_problems() -> &'static [String] {
    match &*REPO_PROBLEMS {
        Ok(problems) => problems,
        Err(error) => panic!("cannot read the locale files: {error}"),
    }
}

fn fixture(name: &str, en: &str, fr: &str) -> io::Result<Fixture> {
    let fixture = Fixture::new(&format!("catalog-{name}"))?;
    fixture.write("en/t.ftl", en)?;
    fixture.write("fr/t.ftl", fr)?;
    Ok(fixture)
}

// verifies: SPEC-0007/AC-6
#[test]
fn same_ids_in_both_languages() {
    let ids: Vec<_> = repo_problems()
        .iter()
        .filter(|p| p.contains("missing in"))
        .collect();
    assert!(ids.is_empty(), "{ids:#?}");
}

// verifies: SPEC-0007/AC-6
#[test]
fn same_variables_per_id() {
    let vars: Vec<_> = repo_problems()
        .iter()
        .filter(|p| p.contains("variables differ"))
        .collect();
    assert!(vars.is_empty(), "{vars:#?}");
}

// verifies: SPEC-0007/AC-3
// verifies: SPEC-0007/AC-6
#[test]
fn files_are_clean() {
    assert!(repo_problems().is_empty(), "{:#?}", repo_problems());
}

// verifies: SPEC-0007/AC-6
#[test]
fn parity_failure_names_the_ids() -> io::Result<()> {
    let f = fixture(
        "negative",
        "t-a = A { $x }\nt-b = B\nt-dup = 1\nt-dup = 2\nbad = X\n",
        "t-a = A { $y }\nt-c = C\u{200B}\n",
    )?;
    let text = parity_problems(&f.dir)
        .map_err(io::Error::other)?
        .join("\n");
    for expected in [
        "t-a: variables differ",
        "t-b: missing in fr",
        "t-c: missing in en",
        "t-dup: defined twice",
        "bad: prefix is not the file stem",
        "contains a control or format character",
    ] {
        assert!(text.contains(expected), "{expected} not in\n{text}");
    }
    Ok(())
}

// verifies: SPEC-0007/AC-6
#[test]
fn live_messages_refuse_selectors_and_terms() -> io::Result<()> {
    for (name, body, id) in [
        ("sel", "live-sel = { $n ->\n *[other] x\n }\n", "live-sel"),
        ("term", "live-term = { -brand }\n", "live-term"),
    ] {
        let f = Fixture::new(&format!("catalog-live-{name}"))?;
        for lang in ["en", "fr"] {
            f.write(
                &format!("{lang}/live.ftl"),
                &format!("live-ok = {{ $n }}\n{body}"),
            )?;
        }
        let text = parity_problems(&f.dir)
            .map_err(io::Error::other)?
            .join("\n");
        assert!(text.contains(id) && text.contains("NotPlain"), "{text}");
        assert!(!text.contains("live-ok"), "{text}");
    }
    Ok(())
}

// verifies: SPEC-0007/AC-6
#[test]
fn unresolved_references_and_escapes_are_flagged() -> io::Result<()> {
    let body = "t-fn = { MISSING(1) }\nt-ref = { t-absent }\nt-term = { -brand }\nt-esc = a{ \"\\u200B\" }b\nt-ok = { $n }\n";
    let f = fixture("unresolved", body, body)?;
    let text = parity_problems(&f.dir)
        .map_err(io::Error::other)?
        .join("\n");
    for id in ["t-fn", "t-ref", "t-term"] {
        assert!(
            text.contains(&format!("{id}: does not resolve")),
            "{id} not in\n{text}"
        );
    }
    assert!(
        text.contains("t-esc: renders a control or format character"),
        "{text}"
    );
    assert!(!text.contains("t-ok"), "{text}");
    Ok(())
}
