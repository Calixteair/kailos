//! Small Markdown helpers shared by the rules.

/// `line` without its HTML comments; `in_comment` carries over line breaks.
pub fn strip_comments(line: &str, in_comment: &mut bool) -> String {
    let mut visible = String::new();
    let mut rest = line;
    while !rest.is_empty() {
        if *in_comment {
            match rest.find("-->") {
                Some(end) => {
                    *in_comment = false;
                    rest = &rest[end + 3..];
                }
                None => rest = "",
            }
        } else if let Some(start) = rest.find("<!--") {
            visible.push_str(&rest[..start]);
            *in_comment = true;
            rest = &rest[start + 4..];
        } else {
            visible.push_str(rest);
            rest = "";
        }
    }
    visible
}
