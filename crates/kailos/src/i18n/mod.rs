//! Translated messages: Fluent files shared by the Rust code and the Bash scripts.
//!
//! Rust code calls [`msg`] with a literal identifier; Bash goes through
//! `kailos msg`. Both use the same lookup and the same English fallback.

pub mod catalog;
pub mod export;
pub mod lang;
pub mod run;

pub use catalog::{Catalog, CatalogError, DirEnv, Problem, Rendered, locale_dir, read_sources};
pub use lang::{Lang, LangSources, select};

/// A named argument of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgValue {
    /// Text, substituted as is.
    Str(String),
    /// Integer, usable as a plural selector.
    Num(i64),
}

impl From<&str> for ArgValue {
    fn from(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

impl From<i64> for ArgValue {
    fn from(value: i64) -> Self {
        Self::Num(value)
    }
}

/// Why a `name=value` argument was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    /// No `=`, or a name that is not an identifier.
    Syntax,
    /// The value holds a control or format character.
    Value {
        /// Name of the offending argument.
        name: String,
    },
}

/// Returns true for the Unicode format characters (`Cf`), such as bidi marks and zero-width spaces.
pub fn is_format_char(c: char) -> bool {
    matches!(c,
        '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}'
        | '\u{890}'..='\u{891}' | '\u{8E2}' | '\u{180E}' | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}'
        | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{110BD}' | '\u{110CD}'
        | '\u{13430}'..='\u{1343F}' | '\u{1BCA0}'..='\u{1BCA3}'
        | '\u{1D173}'..='\u{1D17A}' | '\u{E0001}' | '\u{E0020}'..='\u{E007F}')
}

/// Returns true for characters refused in an argument value: control, format, line and paragraph separators.
pub fn is_invisible_char(c: char) -> bool {
    c.is_control() || is_format_char(c) || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Parses one `name=value` argument; `-?[0-9]+` becomes a number.
pub fn parse_arg(raw: &str) -> Result<(&str, ArgValue), ArgError> {
    let (name, value) = raw.split_once('=').ok_or(ArgError::Syntax)?;
    let mut chars = name.chars();
    let valid_name = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid_name {
        return Err(ArgError::Syntax);
    }
    if value.chars().any(is_invisible_char) {
        return Err(ArgError::Value {
            name: name.to_owned(),
        });
    }
    Ok((
        name,
        canonical_number(value).map_or_else(|| value.into(), ArgValue::Num),
    ))
}

/// Largest absolute value passed as a Fluent number (exact in an `f64`).
const MAX_NUMBER: u64 = 1 << 53;

/// The integer when `value` is in canonical form (`0` or `-?[1-9][0-9]*`) and small enough.
fn canonical_number(value: &str) -> Option<i64> {
    let number: i64 = value.parse().ok()?;
    (number.to_string() == value && number.unsigned_abs() <= MAX_NUMBER).then_some(number)
}

/// Returns the translated message `id`, or the identifier itself when it cannot be found.
///
/// Loads the catalog of the current environment on each call; programs that print
/// several messages load one [`Catalog`] and use [`Catalog::msg`]. `id` must be a
/// literal at every call site (checked by the `i18n_usage` test).
pub fn msg(id: &str, args: &[(&str, ArgValue)]) -> String {
    let dir = locale_dir(&DirEnv::from_env(), crate::privilege::is_root());
    Catalog::load(&dir, select(&LangSources::from_env()))
        .ok()
        .and_then(|catalog| catalog.render(id, args))
        .map_or_else(|| id.to_owned(), |rendered| rendered.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0007/AC-3
    #[test]
    fn numbers_and_strings_are_told_apart() {
        assert_eq!(parse_arg("n=-12"), Ok(("n", ArgValue::Num(-12))));
        assert_eq!(parse_arg("n=1.5"), Ok(("n", "1.5".into())));
        for text in ["+5", "007", "-0", "9007199254740993"] {
            assert_eq!(parse_arg(&format!("n={text}")), Ok(("n", text.into())));
        }
        assert_eq!(parse_arg("n=0"), Ok(("n", ArgValue::Num(0))));
        assert_eq!(
            parse_arg("n=9007199254740992"),
            Ok(("n", ArgValue::Num(1 << 53)))
        );
        assert_eq!(parse_arg("n="), Ok(("n", "".into())));
        let huge = "99999999999999999999";
        assert_eq!(parse_arg(&format!("n={huge}")), Ok(("n", huge.into())));
    }

    // verifies: SPEC-0007/AC-3
    #[test]
    fn invisible_characters_are_refused() {
        for bad in [
            "a\nb",
            "a\u{2068}b",
            "\u{202E}x",
            "a\u{200B}",
            "\u{61C}",
            "a\u{2028}",
        ] {
            assert_eq!(
                parse_arg(&format!("who={bad}")),
                Err(ArgError::Value { name: "who".into() }),
                "{bad:?}"
            );
        }
    }

    // verifies: SPEC-0007/AC-3
    #[test]
    fn malformed_arguments_are_syntax_errors() {
        for bad in ["novalue", "=x", "1a=x", "a b=x"] {
            assert_eq!(parse_arg(bad), Err(ArgError::Syntax), "{bad}");
        }
    }
}
