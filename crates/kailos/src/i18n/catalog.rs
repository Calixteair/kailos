//! Message bundles: locale directory, loading, lookup and English fallback.

use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use fluent_bundle::FluentError;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};

use super::{ArgValue, Lang};

/// System-wide locale directory, installed by the `kailos` package.
pub const SYSTEM_LOCALE_DIR: &str = "/usr/share/kailos/locale";

/// Largest `.ftl` file read, in bytes.
pub const MAX_FTL_BYTES: u64 = 1 << 20;

/// What is wrong with a `.ftl` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The file does not parse; the first error is on this line.
    Syntax {
        /// 1-based line.
        line: usize,
    },
    /// The file defines an identifier already defined in the same language.
    Duplicate {
        /// The identifier.
        id: String,
    },
    /// The file is larger than [`MAX_FTL_BYTES`].
    TooLarge,
    /// A `live-` message uses something other than `{$name}` placeables.
    NotPlain {
        /// The identifier.
        id: String,
    },
    /// A `live-` message holds a tab, which the TSV export cannot carry.
    Tab {
        /// The identifier.
        id: String,
    },
}

/// Why the message files could not be used.
#[derive(Debug)]
pub enum CatalogError {
    /// A directory or file could not be read.
    Unreadable {
        /// What was being read.
        path: PathBuf,
        /// The I/O error.
        source: io::Error,
    },
    /// A `.ftl` file is not usable.
    Invalid {
        /// The offending file.
        path: PathBuf,
        /// What is wrong with it.
        problem: Problem,
    },
}

impl fmt::Display for CatalogError {
    /// Developer diagnostic; the command line prints translated messages instead.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Invalid { path, problem } => write!(f, "{}: {problem:?}", path.display()),
        }
    }
}

impl std::error::Error for CatalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable { source, .. } => Some(source),
            Self::Invalid { .. } => None,
        }
    }
}

/// The environment that decides the locale directory, read once so tests can inject it.
#[derive(Clone, Debug, Default)]
pub struct DirEnv {
    /// `XDG_DATA_HOME`.
    pub xdg_data_home: Option<PathBuf>,
    /// `HOME`.
    pub home: Option<PathBuf>,
}

impl DirEnv {
    /// Reads the environment.
    pub fn from_env() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Self {
            xdg_data_home: var("XDG_DATA_HOME"),
            home: var("HOME"),
        }
    }

    fn user_locale_dir(&self) -> Option<PathBuf> {
        let base = match &self.xdg_data_home {
            Some(dir) if dir.is_absolute() => dir.clone(),
            _ => self.home.as_ref()?.join(".local/share"),
        };
        Some(base.join("kailos/locale"))
    }
}

/// Chooses the locale directory: the user's XDG one when it holds `en/` and the
/// process is not root (C-27), else the system one.
pub fn locale_dir(env: &DirEnv, is_root: bool) -> PathBuf {
    if !is_root
        && let Some(dir) = env.user_locale_dir()
        && dir.join(Lang::En.code()).is_dir()
    {
        return dir;
    }
    PathBuf::from(SYSTEM_LOCALE_DIR)
}

type Bundle = FluentBundle<FluentResource>;

/// A message found, with the arguments it needed and did not get.
#[derive(Debug, PartialEq, Eq)]
pub struct Rendered {
    /// The translated text.
    pub text: String,
    /// Names of the arguments the message uses and the caller did not give; `{$name}` stays in `text`.
    pub missing_args: Vec<String>,
    /// Any other resolver error (unknown function, message or term), as the resolver words it.
    pub problems: Vec<String>,
}

/// The messages of one language, and of English as fallback.
pub struct Catalog {
    selected: Bundle,
    english: Option<Bundle>,
}

impl Catalog {
    /// Loads `dir/<lang>/*.ftl`, plus `dir/en/*.ftl` as fallback.
    ///
    /// English must exist. A missing directory for another language is empty:
    /// every message then falls back to English.
    pub fn load(dir: &Path, lang: Lang) -> Result<Self, CatalogError> {
        let english = load_bundle(dir, Lang::En)?;
        if lang == Lang::En {
            return Ok(Self {
                selected: english,
                english: None,
            });
        }
        Ok(Self {
            selected: load_bundle(dir, lang)?,
            english: Some(english),
        })
    }

    /// Returns true when any language defines message `id`.
    pub fn has(&self, id: &str) -> bool {
        self.selected.has_message(id) || self.english.as_ref().is_some_and(|b| b.has_message(id))
    }

    /// The text of message `id`, or the identifier itself when no language defines it.
    ///
    /// `id` must be a literal at every call site (checked by the `i18n_usage` test).
    pub fn msg(&self, id: &str, args: &[(&str, ArgValue)]) -> String {
        self.render(id, args)
            .map_or_else(|| id.to_owned(), |rendered| rendered.text)
    }

    /// Formats message `id`; `None` when no language defines it.
    pub fn render(&self, id: &str, args: &[(&str, ArgValue)]) -> Option<Rendered> {
        let mut fluent_args = FluentArgs::new();
        for (name, value) in args {
            match value {
                ArgValue::Str(text) => fluent_args.set(*name, text.as_str()),
                ArgValue::Num(number) => fluent_args.set(*name, *number),
            }
        }
        std::iter::once(&self.selected)
            .chain(self.english.as_ref())
            .find_map(|bundle| format_in(bundle, id, &fluent_args))
    }
}

fn format_in(bundle: &Bundle, id: &str, args: &FluentArgs<'_>) -> Option<Rendered> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle
        .format_pattern(pattern, Some(args), &mut errors)
        .into_owned();
    let missing_args: Vec<String> = errors.iter().filter_map(missing_variable).collect();
    let problems = errors
        .iter()
        .filter(|error| missing_variable(error).is_none())
        .map(ToString::to_string)
        .collect();
    Some(Rendered {
        text,
        missing_args,
        problems,
    })
}

fn missing_variable(error: &FluentError) -> Option<String> {
    use fluent_bundle::resolver::errors::{ReferenceKind, ResolverError};
    match error {
        FluentError::ResolverError(ResolverError::Reference(ReferenceKind::Variable { id })) => {
            Some(id.clone())
        }
        _ => None,
    }
}

fn load_bundle(root: &Path, lang: Lang) -> Result<Bundle, CatalogError> {
    let mut bundle = FluentBundle::new(vec![lang.langid()]);
    // Isolation marks would be invisible control characters in shell output (AC-3).
    bundle.set_use_isolating(false);
    let sources = match read_sources(&root.join(lang.code())) {
        // Only English is required: another language may be absent.
        Err(CatalogError::Unreadable { ref source, .. })
            if lang != Lang::En && source.kind() == io::ErrorKind::NotFound =>
        {
            return Ok(bundle);
        }
        other => other?,
    };
    for (path, text) in sources {
        add_source(&mut bundle, path, text)?;
    }
    Ok(bundle)
}

fn add_source(bundle: &mut Bundle, path: PathBuf, text: String) -> Result<(), CatalogError> {
    let invalid = |path: &PathBuf, problem| CatalogError::Invalid {
        path: path.clone(),
        problem,
    };
    let resource = FluentResource::try_new(text.clone()).map_err(|(_, errors)| {
        let start = errors.first().map_or(0, |error| error.pos.start);
        let line = text
            .get(..start)
            .map_or(1, |head| head.matches('\n').count() + 1);
        invalid(&path, Problem::Syntax { line })
    })?;
    bundle.add_resource(resource).map_err(|errors| {
        let id = errors.iter().find_map(|error| match error {
            FluentError::Overriding { id, .. } => Some(id.clone()),
            _ => None,
        });
        invalid(
            &path,
            Problem::Duplicate {
                id: id.unwrap_or_default(),
            },
        )
    })
}

/// Reads the `.ftl` regular files of `dir`, sorted by name, as `(path, text)`.
///
/// Other entries are skipped and a file over [`MAX_FTL_BYTES`] is refused. The
/// one reader of message files: the loader, `--export` and the tests use it.
pub fn read_sources(dir: &Path) -> Result<Vec<(PathBuf, String)>, CatalogError> {
    let unreadable = |path: &Path| {
        let path = path.to_path_buf();
        move |source| CatalogError::Unreadable { path, source }
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(unreadable(dir))? {
        let path = entry.map_err(unreadable(dir))?.path();
        let is_ftl = path.extension().is_some_and(|ext| ext == "ftl");
        if is_ftl && fs::metadata(&path).is_ok_and(|meta| meta.is_file()) {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let mut text = String::new();
            let file = fs::File::open(&path).map_err(unreadable(&path))?;
            file.take(MAX_FTL_BYTES + 1)
                .read_to_string(&mut text)
                .map_err(unreadable(&path))?;
            if text.len() as u64 > MAX_FTL_BYTES {
                let problem = Problem::TooLarge;
                return Err(CatalogError::Invalid { path, problem });
            }
            Ok((path, text))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temporary XDG data home, removed on drop even when an assert fails.
    struct Xdg(PathBuf);

    impl Xdg {
        fn new(name: &str, langs: &[&str]) -> Self {
            let xdg =
                std::env::temp_dir().join(format!("kailos-catalog-{name}-{}", std::process::id()));
            for lang in langs {
                fs::create_dir_all(xdg.join("kailos/locale").join(lang)).expect("fixture dir");
            }
            Self(xdg)
        }

        fn env(&self) -> DirEnv {
            DirEnv {
                xdg_data_home: Some(self.0.clone()),
                ..DirEnv::default()
            }
        }
    }

    impl Drop for Xdg {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn xdg_dir_used_when_not_root() {
        let xdg = Xdg::new("user", &["en"]);
        assert_eq!(locale_dir(&xdg.env(), false), xdg.0.join("kailos/locale"));
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn xdg_dir_ignored_when_root() {
        let xdg = Xdg::new("root", &["en"]);
        assert_eq!(
            locale_dir(&xdg.env(), true),
            PathBuf::from(SYSTEM_LOCALE_DIR)
        );
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn xdg_dir_without_english_is_skipped() {
        let xdg = Xdg::new("noen", &["fr"]);
        assert_eq!(
            locale_dir(&xdg.env(), false),
            PathBuf::from(SYSTEM_LOCALE_DIR)
        );
    }
}
