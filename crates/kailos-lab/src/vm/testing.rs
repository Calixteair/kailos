//! Test doubles for the VM modules, usable from integration tests.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::procs::{Procs, Signal};
use crate::error::Result;

/// A temporary directory removed on drop.
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    /// A new empty directory whose name contains `label`; panics when it
    /// cannot be created (test helper).
    #[allow(clippy::expect_used)]
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("kailos-lab-{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir");
        Self(path)
    }

    /// The directory.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// [`Procs`] with a chosen set of live pids; any signal kills the pid.
#[derive(Debug, Default)]
pub struct FakeProcs {
    alive: RefCell<HashSet<u32>>,
    signals: RefCell<Vec<(u32, Signal)>>,
}

impl FakeProcs {
    /// Nobody is alive.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark `pid` alive.
    pub fn with_alive(self, pid: u32) -> Self {
        self.alive.borrow_mut().insert(pid);
        self
    }

    /// Signals received so far.
    pub fn signals(&self) -> Vec<(u32, Signal)> {
        self.signals.borrow().clone()
    }
}

impl Procs for FakeProcs {
    fn alive(&self, pid: u32, _pid_file: &Path) -> bool {
        self.alive.borrow().contains(&pid)
    }

    fn signal(&self, pid: u32, signal: Signal) -> Result<()> {
        self.signals.borrow_mut().push((pid, signal));
        self.alive.borrow_mut().remove(&pid);
        Ok(())
    }
}
