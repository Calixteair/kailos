//! `kailos msg --export <lang>`: the `live-` messages as `id<TAB>raw pattern`, for the live launcher.
//!
//! The launcher only substitutes `{$name}`: any other construct is refused.

use std::path::Path;

use fluent_syntax::ast::{Entry, Expression, InlineExpression, PatternElement};

use super::Lang;
use super::catalog::{CatalogError, Problem, read_sources};

/// Identifier prefix of the launcher messages.
const LIVE_PREFIX: &str = "live-";

/// Renders the `live-` messages of `dir/<lang>` as sorted `id<TAB>pattern` lines.
///
/// In a pattern, `\` is written `\\` and a line break `\n`; a tab is refused.
pub fn export(dir: &Path, lang: Lang) -> Result<String, CatalogError> {
    let mut lines = Vec::new();
    for (path, source) in read_sources(&dir.join(lang.code()))? {
        let invalid = |problem: Problem| CatalogError::Invalid {
            path: path.clone(),
            problem,
        };
        let resource = fluent_syntax::parser::parse(source.as_str()).map_err(|(_, errors)| {
            let start = errors.first().map_or(0, |error| error.pos.start);
            let line = source
                .get(..start)
                .map_or(1, |head| head.matches('\n').count() + 1);
            invalid(Problem::Syntax { line })
        })?;
        for entry in &resource.body {
            if let Entry::Message(message) = entry
                && message.id.name.starts_with(LIVE_PREFIX)
                && let Some(pattern) = &message.value
            {
                let id = message.id.name;
                let text = raw_pattern(&pattern.elements, id).map_err(&invalid)?;
                lines.push(format!("{id}\t{text}\n"));
            }
        }
    }
    lines.sort();
    Ok(lines.concat())
}

fn raw_pattern(elements: &[PatternElement<&str>], id: &str) -> Result<String, Problem> {
    let mut text = String::new();
    for element in elements {
        match element {
            PatternElement::TextElement { value } if value.contains('\t') => {
                return Err(Problem::Tab { id: id.to_owned() });
            }
            PatternElement::TextElement { value } => {
                text.push_str(&value.replace('\\', "\\\\").replace('\n', "\\n"));
            }
            PatternElement::Placeable {
                expression: Expression::Inline(InlineExpression::VariableReference { id }),
            } => text.push_str(&format!("{{${}}}", id.name)),
            PatternElement::Placeable { .. } => {
                return Err(Problem::NotPlain { id: id.to_owned() });
            }
        }
    }
    Ok(text)
}
