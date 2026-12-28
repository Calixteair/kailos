//! Language selection (SPEC-0007/AC-2).

use std::io::Read;

/// File holding the system-wide language, written by the installer (root).
pub const ETC_LANG_FILE: &str = "/etc/kailos/lang";

/// A language kailOS ships messages for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English, the fallback.
    En,
    /// French.
    Fr,
}

impl Lang {
    /// Maps any tag (`fr`, `fr_FR.UTF-8`, `C`, ...) to a language: `fr*` is French, the rest English.
    pub fn from_tag(tag: &str) -> Self {
        if tag.to_ascii_lowercase().starts_with("fr") {
            Self::Fr
        } else {
            Self::En
        }
    }

    /// The language identifier for Fluent (both shipped codes always parse).
    pub(super) fn langid(self) -> unic_langid::LanguageIdentifier {
        self.code().parse().unwrap_or_default()
    }

    /// The directory name and language code, never taken from user input.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
        }
    }
}

/// Every place the language can come from, read once so tests can inject them.
#[derive(Clone, Debug, Default)]
pub struct LangSources {
    /// `KAILOS_LANG`.
    pub kailos_lang: Option<String>,
    /// First line of [`ETC_LANG_FILE`].
    pub etc_lang: Option<String>,
    /// `LC_ALL`.
    pub lc_all: Option<String>,
    /// `LC_MESSAGES`.
    pub lc_messages: Option<String>,
    /// `LANG`.
    pub lang: Option<String>,
}

impl LangSources {
    /// Reads the environment; [`ETC_LANG_FILE`] only when `KAILOS_LANG` is empty.
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok();
        let kailos_lang = var("KAILOS_LANG");
        let explicit = kailos_lang.as_deref().is_some_and(|v| !v.trim().is_empty());
        // The file is optional: unreadable means "not set".
        let etc_lang = if explicit {
            None
        } else {
            read_first_line(ETC_LANG_FILE)
        };
        Self {
            kailos_lang,
            etc_lang,
            lc_all: var("LC_ALL"),
            lc_messages: var("LC_MESSAGES"),
            lang: var("LANG"),
        }
    }
}

/// First line of `path`, reading at most 256 bytes; `None` when unreadable.
fn read_first_line(path: &str) -> Option<String> {
    let mut text = String::new();
    // A FIFO or device would block the read: regular files only.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    std::fs::File::open(path)
        .ok()?
        .take(256)
        .read_to_string(&mut text)
        .ok()?;
    text.lines().next().map(str::to_owned)
}

/// Picks the language: the first non-empty source, in the order of the spec.
pub fn select(sources: &LangSources) -> Lang {
    [
        &sources.kailos_lang,
        &sources.etc_lang,
        &sources.lc_all,
        &sources.lc_messages,
        &sources.lang,
    ]
    .into_iter()
    .flatten()
    .map(|value| value.trim())
    .find(|value| !value.is_empty())
    .map_or(Lang::En, Lang::from_tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn kailos_lang_wins() {
        let sources = LangSources {
            kailos_lang: s("fr"),
            etc_lang: s("en"),
            lc_all: s("en_US.UTF-8"),
            lc_messages: s("en"),
            lang: s("en"),
        };
        assert_eq!(select(&sources), Lang::Fr);
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn etc_file_before_locale() {
        let sources = LangSources {
            etc_lang: s("fr"),
            lc_all: s("en_US.UTF-8"),
            ..LangSources::default()
        };
        assert_eq!(select(&sources), Lang::Fr);
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn lc_all_before_lang() {
        let sources = LangSources {
            lc_all: s("fr_FR.UTF-8"),
            lc_messages: s("en"),
            lang: s("en"),
            ..LangSources::default()
        };
        assert_eq!(select(&sources), Lang::Fr);
        let sources = LangSources {
            lc_messages: s("en_US"),
            lang: s("fr"),
            ..LangSources::default()
        };
        assert_eq!(select(&sources), Lang::En);
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn fr_prefix_only() {
        for (tag, lang) in [
            ("fr", Lang::Fr),
            ("FR_ca", Lang::Fr),
            ("fr-CA", Lang::Fr),
            ("C", Lang::En),
            ("POSIX", Lang::En),
            ("de_DE", Lang::En),
            ("xfr", Lang::En),
        ] {
            let sources = LangSources {
                lang: s(tag),
                ..LangSources::default()
            };
            assert_eq!(select(&sources), lang, "{tag}");
        }
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn empty_ignored() {
        let sources = LangSources {
            kailos_lang: s(""),
            etc_lang: s("  "),
            lc_all: s(""),
            lang: s("fr_FR"),
            ..LangSources::default()
        };
        assert_eq!(select(&sources), Lang::Fr);
        assert_eq!(select(&LangSources::default()), Lang::En);
    }

    // verifies: SPEC-0007/AC-2
    #[test]
    fn lang_flag_never_a_path() {
        for tag in ["../../etc", "fr/../../etc", "/tmp/x", "fr\0"] {
            let code = Lang::from_tag(tag).code();
            assert!(code == "en" || code == "fr", "{tag}");
        }
    }
}
