//! Helpers shared by the integration tests.
#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use kailos::i18n::Lang;
use kailos::i18n::run::{Env, run};

/// A directory under the target tmpdir, emptied on creation and removed on drop.
pub struct Fixture {
    pub dir: PathBuf,
}

impl Fixture {
    /// Creates an empty fixture named `name` (unique per test).
    pub fn new(name: &str) -> io::Result<Self> {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        match fs::remove_dir_all(&dir) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    /// Writes `text` to `rel` under the fixture, creating the parent directories.
    pub fn write(&self, rel: &str, text: &str) -> io::Result<()> {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The repository's own `locale/` directory.
pub fn repo_locale() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locale")
}

/// Result of one in-process run.
pub struct Output {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `kailos <args>` in-process against `locale_dir` in language `lang`.
pub fn kailos(locale_dir: &Path, lang: Lang, args: &[&str]) -> Output {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let env = Env {
        locale_dir: locale_dir.to_path_buf(),
        lang,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &env, &mut out, &mut err);
    Output {
        code,
        stdout: String::from_utf8_lossy(&out).into_owned(),
        stderr: String::from_utf8_lossy(&err).into_owned(),
    }
}
