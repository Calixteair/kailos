//! Access to the repository: file reads and the git file list.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::error::{Error, Result};

/// A repository root.
#[derive(Debug, Clone)]
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// Use `root`, or the git top level of the current directory.
    pub fn open(root: Option<&Path>) -> Result<Self> {
        let root = match root {
            Some(dir) => dir.to_path_buf(),
            None => PathBuf::from(git(Path::new("."), &["rev-parse", "--show-toplevel"])?.trim()),
        };
        if root.is_dir() {
            Ok(Self { root })
        } else {
            Err(Error::Usage(format!(
                "`{}` is not a directory (use --root <dir>)",
                root.display()
            )))
        }
    }

    /// Absolute path of a repository-relative path.
    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// Read a file; a missing file is an error.
    pub fn read(&self, rel: &str) -> Result<String> {
        fs::read_to_string(self.path(rel)).map_err(|e| Error::io(rel, e))
    }

    /// Read a file, `None` when it does not exist.
    pub fn read_opt(&self, rel: &str) -> Result<Option<String>> {
        match fs::read_to_string(self.path(rel)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::io(rel, e)),
        }
    }

    /// Write a file, creating its parent directories.
    pub fn write(&self, rel: &str, text: &str) -> Result<()> {
        let path = self.path(rel);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| Error::io(rel, e))?;
        }
        fs::write(&path, text).map_err(|e| Error::io(rel, e))
    }

    /// Sorted names of the entries of a directory; empty when it is missing.
    pub fn list_dir(&self, rel: &str) -> Result<Vec<String>> {
        let entries = match fs::read_dir(self.path(rel)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(Error::io(rel, e)),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| Error::io(rel, e))?;
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    /// Files known to git, tracked or staged, sorted: what a clean checkout
    /// (CI) sees, whatever the working tree holds besides.
    pub fn tracked_files(&self) -> Result<Vec<String>> {
        let out = git(&self.root, &["ls-files", "-z", "--cached"])?;
        let mut files: Vec<String> = out
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Tracked files plus untracked, non-ignored ones, sorted.
    pub fn files(&self) -> Result<Vec<String>> {
        let out = git(
            &self.root,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        )?;
        let mut files: Vec<String> = out
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// The merge base of `rev` and `HEAD`. An unknown revision is an error.
    pub fn merge_base(&self, rev: &str) -> Result<String> {
        if rev.is_empty() || rev.starts_with('-') {
            return Err(Error::Usage(format!(
                "`{}` is not a revision (--base needs a branch, tag or commit)",
                crate::report::clean(rev)
            )));
        }
        let commit = format!("{rev}^{{commit}}");
        git(&self.root, &["rev-parse", "--verify", "--quiet", &commit]).map_err(|_| {
            Error::Usage(format!(
                "unknown revision `{}` (--base needs a branch, tag or commit)",
                crate::report::clean(rev)
            ))
        })?;
        let output = git_raw(&self.root, &["merge-base", &commit, "HEAD"])?;
        if output.status.code() == Some(1) && output.stderr.is_empty() {
            return Err(Error::Usage(format!(
                "no common ancestor with `{}`; fetch the full history (e.g. `git fetch --unshallow`, or `fetch-depth: 0` in the checkout)",
                crate::report::clean(rev)
            )));
        }
        check_success(&self.root, &["merge-base"], &output)?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// Files that differ between `base` and the working tree (deletions
    /// included, renames reported as delete plus add), plus untracked,
    /// non-ignored files; sorted.
    pub fn changed_since(&self, base: &str) -> Result<Vec<String>> {
        let tracked = git(
            &self.root,
            &["diff", "--name-only", "--no-renames", "-z", base, "--"],
        )?;
        let untracked = git(
            &self.root,
            &["ls-files", "-z", "--others", "--exclude-standard"],
        )?;
        let mut files: Vec<String> = tracked
            .split('\0')
            .chain(untracked.split('\0'))
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Content of `path` at `rev`; `None` when the file does not exist there.
    pub fn show(&self, rev: &str, path: &str) -> Result<Option<String>> {
        let object = format!("{rev}:{path}");
        if git(&self.root, &["cat-file", "-e", &object]).is_err() {
            return Ok(None);
        }
        git(&self.root, &["show", &object]).map(Some)
    }

    /// `git config <key>` of the repository, `None` when unset.
    pub fn git_config(&self, key: &str) -> Option<String> {
        git(&self.root, &["config", key])
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    }
}

/// Run `git -C <dir> <args>` (arguments never go through a shell).
fn git_raw(dir: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| Error::io("cannot run git", e))
}

/// An error naming the git command when `output` is a failure.
fn check_success(dir: &Path, args: &[&str], output: &Output) -> Result<()> {
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(Error::Git(format!(
        "git {} failed in `{}`: {}",
        args.first().copied().unwrap_or(""),
        dir.display(),
        stderr.trim()
    )))
}

/// Run git and return its standard output.
fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = git_raw(dir, args)?;
    check_success(dir, args, &output)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
