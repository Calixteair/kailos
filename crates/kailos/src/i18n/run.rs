//! The `kailos` command line, runnable in-process: `--version` and `msg`.
//!
//! Exit codes are the shared table of SPEC-0007's plan.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::catalog::{DirEnv, locale_dir};
use super::lang::{LangSources, select};
use super::{
    ArgError, ArgValue, Catalog, CatalogError, Lang, Problem, Rendered, export, is_invisible_char,
    parse_arg,
};

/// Runtime error (here: stdout or stderr cannot be written).
const EXIT_RUNTIME: u8 = 1;
/// Usage error.
const EXIT_USAGE: u8 = 2;
/// Message defined in no language.
const EXIT_NOT_FOUND: u8 = 4;
/// Locale directory or `.ftl` unreadable or invalid.
const EXIT_LOCALE: u8 = 5;

/// What the command line depends on, read once by the binary and injected by tests.
#[derive(Clone, Debug)]
pub struct Env {
    /// Directory holding `en/` and `fr/`.
    pub locale_dir: PathBuf,
    /// Language used when `--lang` is not given.
    pub lang: Lang,
}

impl Env {
    /// Reads the real environment: language, locale directory and identity.
    pub fn from_process() -> Self {
        Self {
            locale_dir: locale_dir(&DirEnv::from_env(), crate::privilege::is_root()),
            lang: select(&LangSources::from_env()),
        }
    }
}

/// What `kailos msg` was asked.
enum MsgRequest<'a> {
    Lookup {
        id: &'a str,
        args: Vec<(&'a str, ArgValue)>,
        lang: Option<Lang>,
    },
    Export(Lang),
}

/// A `msg` command line that is refused.
enum MsgUsage {
    Plain,
    Argument(ArgError),
}

/// Messages for diagnostics: the catalog the process loaded, or the bare identifiers.
struct Say<'a>(Option<&'a Catalog>);

impl Say<'_> {
    /// The translated text, or the id followed by its arguments when no catalog can say it.
    fn msg(&self, id: &str, args: &[(&str, ArgValue)]) -> String {
        let rendered = self.0.and_then(|catalog| catalog.render(id, args));
        rendered.map_or_else(|| bare(id, args), |rendered| rendered.text)
    }
}

fn bare(id: &str, args: &[(&str, ArgValue)]) -> String {
    if args.is_empty() {
        return id.to_owned();
    }
    let list: Vec<String> = args
        .iter()
        .map(|(name, value)| match value {
            ArgValue::Str(text) => format!("{name}={text}"),
            ArgValue::Num(number) => format!("{name}={number}"),
        })
        .collect();
    format!("{id} ({})", list.join(", "))
}

/// Like [`run`] for raw process arguments: one that is not UTF-8 is a usage error.
pub fn run_os(args: &[OsString], env: &Env, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let text: Option<Vec<String>> = args
        .iter()
        .map(|arg| arg.to_str().map(str::to_owned))
        .collect();
    // No arguments is the usage error too.
    run(&text.unwrap_or_default(), env, out, err)
}

/// Runs `kailos <args>`, writing to `out` and `err`; returns the exit code.
pub fn run(args: &[String], env: &Env, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_io(args, env, out, err).unwrap_or(EXIT_RUNTIME)
}

fn run_io(args: &[String], env: &Env, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    if matches!(args, [flag] if flag == "--version" || flag == "-V") {
        writeln!(out, "kailos {}", env!("CARGO_PKG_VERSION"))?;
        return Ok(0);
    }
    let catalog = Catalog::load(&env.locale_dir, env.lang);
    let say = Say(catalog.as_ref().ok());
    match args {
        [command, rest @ ..] if command == "msg" => msg_command(rest, env, &catalog, out, err),
        _ => usage(&say, err),
    }
}

fn usage(say: &Say<'_>, err: &mut dyn Write) -> io::Result<u8> {
    diagnostic(err, &say.msg("cli-usage", &[]))?;
    Ok(EXIT_USAGE)
}

fn parse_msg(raw: &[String]) -> Result<MsgRequest<'_>, MsgUsage> {
    let (mut id, mut args, mut lang, mut export) = (None, Vec::new(), None, None);
    let mut words = raw.iter();
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(MsgUsage::Plain);
        match word.as_str() {
            "-a" => args.push(parse_arg(value()?).map_err(MsgUsage::Argument)?),
            "--lang" => lang = Some(Lang::from_tag(value()?)),
            "--export" => export = Some(Lang::from_tag(value()?)),
            other if other.starts_with('-') || id.is_some() || !is_valid_id(other) => {
                return Err(MsgUsage::Plain);
            }
            other => id = Some(other),
        }
    }
    match (id, export) {
        (Some(id), None) => Ok(MsgRequest::Lookup { id, args, lang }),
        (None, Some(lang)) if args.is_empty() && raw.len() == 2 => Ok(MsgRequest::Export(lang)),
        _ => Err(MsgUsage::Plain),
    }
}

/// `[A-Za-z][A-Za-z0-9_-]*`, the Fluent identifier syntax.
fn is_valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn msg_command(
    raw: &[String],
    env: &Env,
    catalog: &Result<Catalog, CatalogError>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let say = Say(catalog.as_ref().ok());
    match parse_msg(raw) {
        Err(MsgUsage::Plain) => usage(&say, err),
        Err(MsgUsage::Argument(error)) => argument_error(&say, &error, err),
        Ok(MsgRequest::Export(lang)) => match export::export(&env.locale_dir, lang) {
            Ok(text) => write!(out, "{text}").map(|()| 0),
            Err(error) => locale_error(&env.locale_dir, None, &error, &say, out, err),
        },
        Ok(MsgRequest::Lookup { id, args, lang }) => {
            let own;
            let used = match lang.filter(|lang| *lang != env.lang) {
                Some(lang) => {
                    own = Catalog::load(&env.locale_dir, lang);
                    &own
                }
                None => catalog,
            };
            match used {
                Ok(used) => lookup(used, id, &args, &say, out, err),
                Err(error) => locale_error(&env.locale_dir, Some(id), error, &say, out, err),
            }
        }
    }
}

fn argument_error(say: &Say<'_>, error: &ArgError, err: &mut dyn Write) -> io::Result<u8> {
    let text = match error {
        ArgError::Syntax => say.msg("cli-error-argument-syntax", &[]),
        ArgError::Value { name } => say.msg(
            "cli-error-argument-value",
            &[("name", name.as_str().into())],
        ),
    };
    writeln!(err, "{text}")?;
    Ok(EXIT_USAGE)
}

fn lookup(
    catalog: &Catalog,
    id: &str,
    args: &[(&str, ArgValue)],
    say: &Say<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let Some(rendered) = catalog.render(id, args) else {
        writeln!(out, "{id}")?;
        diagnostic(
            err,
            &say.msg("cli-error-id-not-found", &[("id", id.into())]),
        )?;
        return Ok(EXIT_NOT_FOUND);
    };
    if rendered
        .text
        .chars()
        .any(|c| c != '\n' && is_invisible_char(c))
    {
        writeln!(out, "{id}")?;
        diagnostic(
            err,
            &say.msg("cli-error-message-invisible", &[("id", id.into())]),
        )?;
        return Ok(EXIT_LOCALE);
    }
    writeln!(out, "{}", rendered.text)?;
    warnings(&rendered, id, say, err)?;
    Ok(0)
}

fn warnings(rendered: &Rendered, id: &str, say: &Say<'_>, err: &mut dyn Write) -> io::Result<()> {
    for name in &rendered.missing_args {
        let args = [("id", id.into()), ("name", name.as_str().into())];
        diagnostic(err, &say.msg("cli-warn-argument-missing", &args))?;
    }
    for reason in &rendered.problems {
        let args = [("id", id.into()), ("reason", reason.as_str().into())];
        diagnostic(err, &say.msg("cli-warn-message-error", &args))?;
    }
    Ok(())
}

/// Writes a diagnostic line to stderr, control and format characters replaced (line breaks kept).
fn diagnostic(err: &mut dyn Write, text: &str) -> io::Result<()> {
    let safe: String = text
        .chars()
        .map(|c| {
            if c != '\n' && is_invisible_char(c) {
                '?'
            } else {
                c
            }
        })
        .collect();
    writeln!(err, "{safe}")
}

/// `text` with control and format characters replaced, safe to print in a terminal.
fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if is_invisible_char(c) { '?' } else { c })
        .collect()
}

/// The translated line describing why the message files cannot be used.
fn locale_detail(say: &Say<'_>, error: &CatalogError) -> String {
    match error {
        CatalogError::Unreadable { path, source } => say.msg(
            "cli-error-locale-unreadable",
            &[
                ("path", printable(&path.to_string_lossy()).as_str().into()),
                ("reason", printable(&source.to_string()).as_str().into()),
            ],
        ),
        CatalogError::Invalid { path, problem } => {
            let path = printable(&path.to_string_lossy());
            let path = ("path", path.as_str().into());
            match problem {
                Problem::Syntax { line } => say.msg(
                    "cli-error-locale-syntax",
                    &[path, ("line", i64::try_from(*line).unwrap_or(0).into())],
                ),
                Problem::Duplicate { id } => say.msg(
                    "cli-error-locale-duplicate",
                    &[path, ("id", id.as_str().into())],
                ),
                Problem::TooLarge => say.msg("cli-error-locale-too-large", &[path]),
                Problem::NotPlain { id } => say.msg(
                    "cli-error-locale-not-plain",
                    &[path, ("id", id.as_str().into())],
                ),
                Problem::Tab { id } => {
                    say.msg("cli-error-locale-tab", &[path, ("id", id.as_str().into())])
                }
            }
        }
    }
}

/// Reports an unusable locale directory; the id still goes to stdout so a script never gets an empty string.
fn locale_error(
    dir: &Path,
    id: Option<&str>,
    error: &CatalogError,
    say: &Say<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(id) = id {
        writeln!(out, "{id}")?;
    }
    let path = printable(&dir.to_string_lossy());
    let text = say.msg("cli-error-locale", &[("path", path.as_str().into())]);
    diagnostic(err, &format!("{text}\n{}", locale_detail(say, error)))?;
    Ok(EXIT_LOCALE)
}
