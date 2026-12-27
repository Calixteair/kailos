//! Resource limits (AC-17), checked under an exclusive lock on the data root.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::Limits;
use crate::error::{LabError, Result};
use crate::paths::Paths;

const GIB: u64 = 1 << 30;
const LOCK_TIMEOUT: Duration = Duration::from_secs(60);
/// An image download and build may take this long before another command
/// gives up waiting for it.
const IMAGE_LOCK_TIMEOUT: Duration = Duration::from_secs(3600);
const LOCK_RETRY: Duration = Duration::from_millis(50);

/// What a command asks for; checked against [`Limits`] under the data lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    /// Memory of the new VM in MiB.
    pub memory_mb: u32,
    /// CPUs of the new VM.
    pub cpus: u32,
    /// Disk space the request is expected to allocate, in bytes.
    pub disk_bytes: u64,
}

/// Exclusive lock on the data root; released when dropped.
#[derive(Debug)]
pub struct DataLock {
    _file: File,
}

/// Take the exclusive lock of `paths.lock()` (creating the data root if
/// needed), waiting up to a minute. Hold it across check and create, so
/// concurrent calls cannot exceed the limits.
pub fn lock(paths: &Paths) -> Result<DataLock> {
    lock_file(paths, &paths.lock(), LOCK_TIMEOUT)
}

/// Take the exclusive lock of `paths.image_lock()`, waiting up to an hour:
/// one process at a time downloads and builds images.
pub fn lock_image(paths: &Paths) -> Result<DataLock> {
    lock_file(paths, &paths.image_lock(), IMAGE_LOCK_TIMEOUT)
}

fn lock_file(paths: &Paths, path: &Path, timeout: Duration) -> Result<DataLock> {
    std::fs::create_dir_all(paths.data())
        .map_err(|err| LabError::Env(format!("cannot create {}: {err}", paths.data().display())))?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|err| LabError::Env(format!("cannot open {}: {err}", path.display())))?;
    let start = Instant::now();
    while file.try_lock().is_err() {
        if start.elapsed() > timeout {
            return Err(LabError::Env(format!(
                "another kailos-lab command holds {} (waited {}s)",
                path.display(),
                timeout.as_secs()
            )));
        }
        sleep(LOCK_RETRY);
    }
    Ok(DataLock { _file: file })
}

/// Refuse the request when it would exceed a limit; the error names it
/// (`max_vms`, `memory_mb`, `cpus`, `disk_gb`). Call it holding [`lock`].
pub fn check(limits: &Limits, paths: &Paths, request: &Request) -> Result<()> {
    let vms = vm_count(paths)?;
    if vms >= limits.max_vms {
        return Err(limit(
            "max_vms",
            format!("{vms} VMs exist, at most {}", limits.max_vms),
        ));
    }
    if request.memory_mb > limits.memory_mb {
        return Err(limit(
            "memory_mb",
            format!(
                "{} MiB requested, at most {}",
                request.memory_mb, limits.memory_mb
            ),
        ));
    }
    if request.cpus > limits.cpus {
        return Err(limit(
            "cpus",
            format!("{} CPUs requested, at most {}", request.cpus, limits.cpus),
        ));
    }
    check_disk(limits, paths, request.disk_bytes, "remove VMs or images")
}

/// Refuse `bytes` more on the data volume when it would exceed `disk_gb`;
/// `advice` ends the message. Call it holding [`lock`].
pub fn check_disk(limits: &Limits, paths: &Paths, bytes: u64, advice: &str) -> Result<()> {
    let used = disk_usage(paths.data())?;
    let budget = u64::from(limits.disk_gb) * GIB;
    if used.saturating_add(bytes) > budget {
        return Err(limit(
            "disk_gb",
            format!(
                "{} MiB used plus {} MiB expected, at most {} GiB; {advice}",
                used >> 20,
                bytes >> 20,
                limits.disk_gb
            ),
        ));
    }
    Ok(())
}

/// Allocated size in bytes of one file (0 when it is missing).
pub fn allocated_bytes(path: &Path) -> u64 {
    std::fs::symlink_metadata(path).map_or(0, |meta| meta.blocks() * 512)
}

fn limit(name: &str, detail: String) -> LabError {
    LabError::Limit {
        name: name.into(),
        detail,
    }
}

/// Number of VM directories (every created VM counts, running or not).
pub fn vm_count(paths: &Paths) -> Result<u32> {
    let Ok(entries) = std::fs::read_dir(paths.vms_dir()) else {
        return Ok(0);
    };
    let dirs = entries
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .count();
    Ok(u32::try_from(dirs).unwrap_or(u32::MAX))
}

/// Allocated size in bytes of every file under `root` (blocks, not apparent
/// size: sparse disks count for what they really use). Symlinks are skipped.
pub fn disk_usage(root: &Path) -> Result<u64> {
    let mut total = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => {
                return Err(LabError::Env(format!(
                    "cannot read {}: {err}",
                    dir.display()
                )));
            }
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                total += meta.blocks() * 512;
            }
        }
    }
    Ok(total)
}
