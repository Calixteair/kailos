//! Path patterns of a plan's `## Files touched` table: `{a,b}` braces, `*`
//! inside a segment, `**` across segments, a trailing `/` for a whole directory.

/// Upper bound on the expansion of one pattern (nested braces multiply).
const MAX_EXPANSIONS: usize = 256;

/// A compiled pattern (the braces already expanded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    alternatives: Vec<Vec<String>>,
}

impl Pattern {
    /// Compile a pattern as written in the plan.
    pub fn new(text: &str) -> Self {
        let text = text.trim().trim_start_matches("./");
        let alternatives = expand_braces(text)
            .into_iter()
            .map(|alt| segments_of(&alt))
            .collect();
        Self { alternatives }
    }

    /// True when `path` (repository-relative, `/` separated) matches.
    pub fn matches(&self, path: &str) -> bool {
        let parts: Vec<&str> = path.split('/').collect();
        self.alternatives
            .iter()
            .any(|alt| match_segments(alt, &parts))
    }
}

/// Split into segments; a trailing `/` means everything below the directory.
fn segments_of(pattern: &str) -> Vec<String> {
    let mut segments: Vec<String> = pattern.split('/').map(str::to_owned).collect();
    if segments.last().is_some_and(String::is_empty) {
        segments.pop();
        segments.push("**".to_owned());
    }
    segments
}

/// Expand the first `{a,b}` group recursively; an unbalanced `{` stays literal.
fn expand_braces(text: &str) -> Vec<String> {
    let Some(open) = text.find('{') else {
        return vec![text.to_owned()];
    };
    let Some((close, options)) = split_group(text, open) else {
        return vec![text.to_owned()];
    };
    let (head, tail) = (&text[..open], &text[close + 1..]);
    let mut out = Vec::new();
    for option in options {
        for expanded in expand_braces(&format!("{head}{option}{tail}")) {
            if out.len() < MAX_EXPANSIONS {
                out.push(expanded);
            }
        }
    }
    out
}

/// The matching `}` of the `{` at `open` and the top-level comma-separated options.
fn split_group(text: &str, open: usize) -> Option<(usize, Vec<&str>)> {
    let (mut depth, mut start) = (0usize, open + 1);
    let mut options = Vec::new();
    for (i, c) in text.char_indices().skip_while(|(i, _)| *i < open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    options.push(&text[start..i]);
                    return Some((i, options));
                }
            }
            ',' if depth == 1 => {
                options.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    None
}

fn match_segments(pattern: &[String], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((first, rest)) if first == "**" => {
            (0..=path.len()).any(|skip| match_segments(rest, &path[skip..]))
        }
        Some((first, rest)) => path
            .split_first()
            .is_some_and(|(head, tail)| match_segment(first, head) && match_segments(rest, tail)),
    }
}

/// `*` matches any run of characters within one segment.
fn match_segment(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if p.get(pi) == Some(&'*') {
            star = Some((pi, ti));
            pi += 1;
        } else if p.get(pi) == t.get(ti) {
            pi += 1;
            ti += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(pattern: &str, path: &str) -> bool {
        Pattern::new(pattern).matches(path)
    }

    // verifies: SPEC-0002/AC-8
    #[test]
    fn exact_star_and_double_star() {
        assert!(hit("justfile", "justfile"));
        assert!(!hit("justfile", "a/justfile"));
        assert!(hit("src/*.rs", "src/a.rs"));
        assert!(!hit("src/*.rs", "src/x/a.rs"));
        assert!(hit("tests/**", "tests/a/b.bats"));
        assert!(hit("a/**/b.rs", "a/b.rs"));
        assert!(hit("a/**/b.rs", "a/x/y/b.rs"));
        assert!(hit("docs/decisions/NNNN-*.md", "docs/decisions/NNNN-x.md"));
    }

    // verifies: SPEC-0002/AC-8
    #[test]
    fn braces_and_directories() {
        assert!(hit("c/{Cargo.toml,src/*.rs}", "c/Cargo.toml"));
        assert!(hit("c/{Cargo.toml,src/*.rs}", "c/src/lib.rs"));
        assert!(!hit("c/{Cargo.toml,src/*.rs}", "c/README.md"));
        assert!(hit("x/{a,b{1,2}}/f", "x/b2/f"));
        assert!(hit("dir/", "dir/deep/file"));
        assert!(hit("{broken", "{broken"));
    }
}
