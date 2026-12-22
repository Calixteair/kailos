//! A small Rust lexer that separates, line by line, the code (string and char
//! literals blanked) from the comment text. It exists so that `#[test]` or
//! `verifies:` written inside a string literal is never mistaken for the real
//! thing.

/// One source line after lexing.
#[derive(Debug, Default, Clone)]
pub struct Line {
    /// Code with literals blanked and comments removed.
    pub code: String,
    /// Comment text of the line (without the `//` or `/*` marker), if any.
    pub comment: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Code,
    LineComment,
    Block(u32),
    Str,
    Raw(usize),
}

struct Lexer<'a> {
    chars: &'a [char],
    lines: Vec<Line>,
    state: State,
}

/// Lex a whole file.
pub fn lex(src: &str) -> Vec<Line> {
    let chars: Vec<char> = src.chars().collect();
    let mut lexer = Lexer {
        chars: &chars,
        lines: vec![Line::default()],
        state: State::Code,
    };
    let mut i = 0;
    while i < chars.len() {
        i += lexer.step(i);
    }
    lexer.lines
}

impl Lexer<'_> {
    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn line(&mut self) -> &mut Line {
        // `lines` always holds at least one element.
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    fn code(&mut self, c: char) {
        self.line().code.push(c);
    }

    fn comment(&mut self, c: char) {
        self.line().comment.get_or_insert_with(String::new).push(c);
    }

    fn begin_comment(&mut self) {
        self.line().comment.get_or_insert_with(String::new);
    }

    /// Consume at least one char starting at `i`; return how many.
    fn step(&mut self, i: usize) -> usize {
        let Some(c) = self.at(i) else { return 1 };
        if c == '\n' {
            self.lines.push(Line::default());
            if self.state == State::LineComment {
                self.state = State::Code;
            }
            return 1;
        }
        match self.state {
            State::Code => self.step_code(i, c),
            State::LineComment => {
                self.comment(c);
                1
            }
            State::Block(depth) => self.step_block(i, c, depth),
            State::Str => self.step_str(i, c),
            State::Raw(hashes) => self.step_raw(i, c, hashes),
        }
    }

    fn step_code(&mut self, i: usize, c: char) -> usize {
        match (c, self.at(i + 1)) {
            ('/', Some('/' | '*')) => self.open_comment(i),
            ('"', _) => {
                self.code(' ');
                self.state = State::Str;
                1
            }
            ('\'', _) => self.step_quote(i),
            ('b', Some('\'')) if !self.after_ident(i) => {
                self.code(' ');
                1 + self.step_quote(i + 1)
            }
            ('b' | 'c' | 'r', _) if self.literal_prefix(i).is_some() => {
                let (state, len) = self.literal_prefix(i).unwrap_or((State::Str, 1));
                self.state = state;
                for _ in 0..len {
                    self.code(' ');
                }
                len
            }
            _ => {
                self.code(c);
                1
            }
        }
    }

    /// `//` or `/*` at `i`.
    fn open_comment(&mut self, i: usize) -> usize {
        self.begin_comment();
        self.state = if self.at(i + 1) == Some('/') {
            State::LineComment
        } else {
            State::Block(1)
        };
        2
    }

    /// True when the char before `i` belongs to an identifier.
    fn after_ident(&self, i: usize) -> bool {
        i.checked_sub(1)
            .and_then(|p| self.at(p))
            .is_some_and(|p| p.is_alphanumeric() || p == '_')
    }

    /// A prefixed literal opening at `i` (not inside an identifier): `r"`,
    /// `r#"`, `br#"`, `cr#"`, `b"`, `c"`. Returns the state it enters and the
    /// length of the prefix, quote included.
    fn literal_prefix(&self, i: usize) -> Option<(State, usize)> {
        if self.after_ident(i) {
            return None;
        }
        let mut at = i;
        if matches!(self.at(at), Some('b' | 'c')) {
            at += 1;
        }
        let raw = self.at(at) == Some('r');
        let hashes = if raw {
            at += 1;
            self.chars[at..].iter().take_while(|&&c| c == '#').count()
        } else {
            0
        };
        at += hashes;
        if self.at(at) != Some('"') {
            return None;
        }
        let state = if raw { State::Raw(hashes) } else { State::Str };
        Some((state, at + 1 - i))
    }

    /// A char literal (blanked) or a lifetime tick (kept).
    fn step_quote(&mut self, i: usize) -> usize {
        let len = match (self.at(i + 1), self.at(i + 2)) {
            (Some('\\'), _) => self.escaped_char_len(i),
            (Some(c), Some('\'')) if c != '\n' => 3,
            _ => 1,
        };
        if len == 1 {
            self.code('\'');
        } else {
            for _ in 0..len {
                self.code(' ');
            }
        }
        len
    }

    /// Length of `'\n'`, `'\''`, `'\u{1F600}'` starting at `i` (1 when unclosed on the line).
    fn escaped_char_len(&self, i: usize) -> usize {
        let close = self.chars[(i + 3).min(self.chars.len())..]
            .iter()
            .take_while(|&&c| c != '\n')
            .position(|&c| c == '\'');
        close.map_or(1, |p| p + 4)
    }

    fn step_block(&mut self, i: usize, c: char, depth: u32) -> usize {
        match (c, self.at(i + 1)) {
            ('*', Some('/')) => {
                self.state = if depth == 1 {
                    State::Code
                } else {
                    State::Block(depth - 1)
                };
                2
            }
            ('/', Some('*')) => {
                self.state = State::Block(depth + 1);
                2
            }
            _ => {
                self.comment(c);
                1
            }
        }
    }

    fn step_str(&mut self, i: usize, c: char) -> usize {
        self.code(' ');
        match c {
            '\\' if self.at(i + 1).is_some_and(|n| n != '\n') => {
                self.code(' ');
                2
            }
            '"' => {
                self.state = State::Code;
                1
            }
            _ => 1,
        }
    }

    fn step_raw(&mut self, i: usize, c: char, hashes: usize) -> usize {
        let closes = c == '"' && (1..=hashes).all(|k| self.at(i + k) == Some('#'));
        if closes {
            self.state = State::Code;
            for _ in 0..=hashes {
                self.code(' ');
            }
            hashes + 1
        } else {
            self.code(' ');
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(src: &str) -> Vec<String> {
        lex(src).iter().map(|l| l.code.trim().to_owned()).collect()
    }

    // verifies: SPEC-0002/AC-3
    #[test]
    fn literals_and_comments_are_removed_from_code() {
        let src = "let a = \"#[te\\\"st]\"; // c1\nlet b = r#\"x \" #[test]\"#; /* c2\n c3 */ let c = '\"'; let d: &'a str;\n";
        let lines = lex(src);
        assert!(lines.iter().all(|l| !l.code.contains("#[")));
        assert_eq!(lines[0].comment.as_deref(), Some(" c1"));
        assert_eq!(lines[2].comment.as_deref(), Some(" c3 "));
        assert!(lines[2].code.contains("let d: &'a str;"));
    }

    // verifies: SPEC-0002/AC-3
    #[test]
    fn prefixed_literals_do_not_swallow_the_next_test() {
        for literal in [
            "br#\"x\" #[test]\"#",
            "cr#\"x\" #[test]\"#",
            "b\"a\\\"#[test]\"",
            "c\"a\\\"#[test]\"",
            "b'\"'",
            "'\\''",
            "'\\u{22}'",
            "b'\\''",
        ] {
            let lines = lex(&format!("let a = {literal};\n#[test]\nfn t() {{}}\n"));
            assert!(
                !lines[0].code.contains("#["),
                "{literal}: {:?}",
                lines[0].code
            );
            assert_eq!(lines[1].code, "#[test]", "{literal}");
            assert_eq!(lines[2].code, "fn t() {}", "{literal}");
        }
    }

    // verifies: SPEC-0002/AC-3
    #[test]
    fn lifetimes_stay_code_and_chars_are_blanked() {
        let lines = lex("fn f<'a, 'static>(x: &'a str) -> char { 'x' }\n");
        assert_eq!(
            lines[0].code,
            "fn f<'a, 'static>(x: &'a str) -> char {     }"
        );
    }

    // verifies: SPEC-0002/AC-3
    #[test]
    fn attributes_survive_and_line_numbers_match() {
        let c = codes("#[test]\n\nfn a() {}\n");
        assert_eq!(c, ["#[test]", "", "fn a() {}", ""]);
    }

    // verifies: SPEC-0002/AC-3
    #[test]
    fn multiline_strings_keep_line_count() {
        let src = "let s = \"a\\\n#[test]\nb\";\nfn x() {}\n";
        let lines = lex(src);
        assert_eq!(lines.len(), 5);
        assert!(lines[3].code.contains("fn x()"));
        assert!(lines.iter().all(|l| !l.code.contains("#[test]")));
    }
}
