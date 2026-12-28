//! `new <slug>`: create `specs/NNNN-<slug>/` from `specs/_template/`.

use std::fs;

use crate::date;
use crate::error::{Error, Result};
use crate::header;
use crate::repo::Repo;
use crate::spec;
use crate::spec_check::AUTHOR_PLACEHOLDER;

const TEMPLATE_FILES: [&str; 3] = ["spec.md", "plan.md", "tasks.md"];

/// True for `[a-z0-9-]+` without leading, trailing or doubled hyphens.
fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.split('-').all(|part| !part.is_empty())
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Next free spec number: one after the highest existing.
fn next_number(repo: &Repo) -> Result<u32> {
    let highest = repo
        .list_dir("specs")?
        .iter()
        .filter_map(|n| spec::number_of(n))
        .max()
        .unwrap_or(0);
    Ok(highest + 1)
}

/// Fill the placeholders of a template file; `author` replaces the handle placeholder.
fn fill(text: &str, id: &str, today: &str, author: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let line = if line.starts_with("id:") || line.starts_with("spec:") || line.starts_with("# ")
        {
            line.replace("SPEC-NNNN", id)
        } else if line.starts_with("created:") || line.starts_with("updated:") {
            line.replace("YYYY-MM-DD", today)
        } else if let (true, Some(handle)) = (line.starts_with("author:"), author) {
            line.replace(AUTHOR_PLACEHOLDER, handle)
        } else {
            line.to_owned()
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The template files with their placeholders filled.
fn filled_templates(
    repo: &Repo,
    id: &str,
    author: Option<&str>,
) -> Result<Vec<(&'static str, String)>> {
    let today = date::today_utc();
    let mut files = Vec::new();
    for name in TEMPLATE_FILES {
        let template = format!("specs/_template/{name}");
        let text = repo
            .read_opt(&template)?
            .ok_or_else(|| Error::Refused(format!("template `{template}` is missing")))?;
        files.push((name, fill(&text, id, &today, author)));
    }
    Ok(files)
}

/// Create the spec; returns its directory (repository-relative).
pub fn create(repo: &Repo, slug: &str) -> Result<String> {
    if !valid_slug(slug) {
        return Err(Error::Usage(format!(
            "`{slug}` is not a valid slug: use lowercase letters, digits and single hyphens"
        )));
    }
    let number = next_number(repo)?;
    let dir = format!("specs/{number:04}-{slug}");
    let id = format!("SPEC-{number:04}");
    // A dedicated key, never `user.name`: a contributor's name must not land
    // in a spec unless they chose to publish it as their handle.
    let author = repo
        .git_config("kailos.handle")
        .filter(|n| header::is_handle(n));
    let files = filled_templates(repo, &id, author.as_deref())?;
    fs::create_dir(repo.path(&dir)).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            Error::Refused(format!("`{dir}` already exists"))
        } else {
            Error::io(&dir, e)
        }
    })?;
    for (name, text) in files {
        let path = format!("{dir}/{name}");
        fs::write(repo.path(&path), text).map_err(|e| Error::io(path, e))?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: SPEC-0002/AC-10
    #[test]
    fn slugs_are_lowercase_words() {
        for ok in ["a", "kailos-watch", "x1-y2"] {
            assert!(valid_slug(ok), "{ok}");
        }
        for bad in ["", "-a", "a-", "a--b", "A", "a_b", "a/b", "../x"] {
            assert!(!valid_slug(bad), "{bad}");
        }
    }

    // verifies: SPEC-0002/AC-10
    #[test]
    fn fill_only_touches_header_and_titles() {
        let text = "---\nid: SPEC-NNNN\nauthor: <github-handle>\ncreated: YYYY-MM-DD\n---\n# SPEC-NNNN — T\n`// verifies: SPEC-NNNN/AC-n`\n";
        let out = fill(text, "SPEC-0009", "2026-12-22", Some("me"));
        assert!(out.contains("id: SPEC-0009\nauthor: me\ncreated: 2026-12-22\n"));
        assert!(out.contains("# SPEC-0009 — T"));
        assert!(out.contains("`// verifies: SPEC-NNNN/AC-n`"));
        assert!(fill(text, "SPEC-0009", "d", None).contains("author: <github-handle>"));
    }
}
