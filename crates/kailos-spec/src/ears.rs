//! EARS grammar of acceptance criteria:
//! `[WHERE x,] [WHILE x,] [WHEN x,] [IF x, THEN] [THE] <component> SHALL <response>`.
//! `WHEN` and `IF` may combine (`WHEN x, IF y, THEN THE … SHALL …`); the order
//! is always WHERE, WHILE, WHEN, IF. `SHALL:` may introduce a list.
//! A criterion without a prefix is ubiquitous and must start with `THE`.
//! Placeholders such as `…` count as text, so a fresh template passes.

/// Prefix keywords with their position in the sentence: `WHERE`, `WHILE`,
/// `WHEN`, then `IF`.
const KEYWORDS: [(&str, u8); 4] = [("WHERE", 0), ("WHILE", 1), ("WHEN", 2), ("IF", 3)];

/// Blank the content of inline code spans so their text cannot be mistaken
/// for grammar (`` `a, THEN b` ``).
fn mask_code_spans(text: &str) -> String {
    let mut inside = false;
    text.chars()
        .map(|c| match (c, inside) {
            ('`', _) => {
                inside = !inside;
                '`'
            }
            (_, true) => '_',
            _ => c,
        })
        .collect()
}

fn keyword_of(segment: &str) -> Option<(&'static str, u8)> {
    KEYWORDS.iter().copied().find(|(kw, _)| {
        segment
            .strip_prefix(kw)
            .is_some_and(|rest| rest.starts_with(' '))
    })
}

fn non_empty<'a>(component: &'a str, what: &str) -> Result<&'a str, String> {
    let component = component.strip_prefix("THE ").unwrap_or(component).trim();
    if component.is_empty() || component == "THE" {
        Err(format!("{what} is missing before SHALL"))
    } else {
        Ok(component)
    }
}

/// Split the head at the comma that ends the clauses: before `THEN` (IF
/// pattern), before `THE`, or at the last comma. Returns the clauses, the
/// component and whether `THEN` was used.
fn split_component(head: &str) -> Option<(&str, &str, bool)> {
    if let Some(at) = head.find(", THEN ") {
        return Some((&head[..at], &head[at + ", THEN ".len()..], true));
    }
    let at = head.find(", THE ").or_else(|| head.rfind(", "))?;
    Some((&head[..at], &head[at + 2..], false))
}

/// Validate the part before `SHALL` when it starts with a prefix keyword.
fn check_prefixed(head: &str) -> Result<(), String> {
    let Some((clauses, component, then_used)) = split_component(head) else {
        return Err("a WHERE / WHILE / WHEN / IF clause must end with a comma".to_owned());
    };
    let mut rank = None;
    let mut last = "";
    for (kw, r) in clauses.split(", ").filter_map(keyword_of) {
        if rank.is_some_and(|prev| r <= prev) {
            return Err(format!(
                "`{kw}` is out of order: use WHERE, WHILE, WHEN, IF in that order, each once"
            ));
        }
        rank = Some(r);
        last = kw;
    }
    if (last == "IF") != then_used {
        return Err(if then_used {
            "`, THEN` only follows an IF clause".to_owned()
        } else {
            "an IF clause must be followed by `, THEN`".to_owned()
        });
    }
    if keyword_of(component).is_some() {
        return Err("the component is missing before SHALL".to_owned());
    }
    non_empty(component, "the component").map(|_| ())
}

/// A clause that names a SHALL: the first SHALL ended a head that lost its
/// component, so the condition itself contains a SHALL.
fn shall_in_condition(head: &str, response: &str) -> bool {
    keyword_of(head).is_some() && split_component(head).is_none() && response.contains(" SHALL")
}

/// Check one criterion text (continuation lines already joined by spaces).
/// `SHALL:` (a list follows on the next lines) is a response.
pub fn check(text: &str) -> Result<(), String> {
    let masked = mask_code_spans(text);
    let Some(at) = masked.find(" SHALL") else {
        return Err("no SHALL: write `<component> SHALL <response>`".to_owned());
    };
    let (head, tail) = masked.split_at(at);
    let after = &tail[" SHALL".len()..];
    let (response, listed) = after
        .strip_prefix(':')
        .map_or((after, false), |list| (list, true));
    if !listed && !response.is_empty() && !response.starts_with(' ') {
        return Err("no SHALL: write `<component> SHALL <response>`".to_owned());
    }
    if !listed && response.trim().is_empty() {
        return Err("nothing follows SHALL: state the response".to_owned());
    }
    let head = head.trim();
    if let Some(component) = head.strip_prefix("THE ") {
        return non_empty(component, "the component").map(|_| ());
    }
    if keyword_of(head).is_none() {
        return Err("a criterion without WHERE / WHILE / WHEN / IF must start with THE".to_owned());
    }
    if shall_in_condition(head, response) {
        return Err("SHALL appears inside the condition: the clauses before the comma describe a situation, SHALL belongs to the response only".to_owned());
    }
    check_prefixed(head)
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0002/AC-6
    #[test]
    fn accepts_the_five_patterns() {
        for ok in [
            "THE repository SHALL contain `LICENSE-MIT`.",
            "WHEN `just x` runs, THE task runner SHALL run, fail or stop.",
            "WHILE the branch is named `a, THEN b`, THE hook SHALL refuse edits.",
            "IF a staged change fails, THEN THE hook SHALL block it.",
            "IF a criterion has no row, THEN `kailos-spec check` SHALL fail.",
            "WHERE the branch has no number, THE hook SHALL allow edits.",
            "WHERE x, WHILE y, WHEN z, THE tool SHALL do w",
            "WHEN a, IF b, THEN THE tool SHALL do w",
            "WHERE x, WHEN a, IF b, THEN `kailos-spec check` SHALL fail.",
            "THE tool SHALL:",
            "WHEN a, THE tool SHALL: do a, do b",
            "WHEN …, THE … SHALL …",
            "IF …, THEN THE … SHALL …",
        ] {
            assert_eq!(check(ok), Ok(()), "{ok}");
        }
    }

    // verifies: SPEC-0002/AC-6
    #[test]
    fn rejects_text_outside_the_grammar() {
        for bad in [
            "The tool should work",
            "WHEN a thing happens THE tool SHALL work",
            "Users SHALL be happy",
            "THE tool SHALL",
            "THE tool MUST work",
            "IF a thing happens, THE tool SHALL work",
            "WHILE a, WHERE b, THE tool SHALL work",
            "WHEN a, WHEN b, THE tool SHALL work",
            "WHEN a, SHALL work",
            "THE SHALL work",
            "IF a, WHEN b, THEN THE tool SHALL work",
            "WHEN a, IF b, THE tool SHALL work",
            "WHEN a, THEN THE tool SHALL work",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }

    // verifies: SPEC-0002/AC-6
    #[test]
    fn a_shall_inside_the_condition_is_named() {
        let err = check("WHEN the tool SHALL fail, THE hook SHALL block it").unwrap_err();
        assert!(err.contains("SHALL appears inside the condition"), "{err}");
    }
}
