//! Base and ready images.
//!
//! A **base** image is the official Arch cloud image, checked against its
//! published SHA256 and its detached signature before anything uses it. A
//! **ready** image is the base with a full system upgrade, the `lab` user and
//! its SSH key, guest tools and the first-boot services disabled; it is
//! rebuilt when it gets older than `image.max_age_days`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, SystemTime};

use crate::config::LabConfig;
use crate::error::{LabError, Result};
use crate::exec::{Clock, Runner};
use crate::limits;
use crate::paths::{Paths, REPO};
use crate::prune;
use crate::seed::{self, Provision, SeedSpec};

/// Where the Arch cloud images are published.
const IMAGES_URL: &str = "https://geo.mirror.pkgbuild.com/images";
/// The arch-boxes public key, relative to the repository root.
const KEY_FILE: &str = "lab/keys/arch-boxes.asc";
/// UEFI variables template (Arch `edk2-ovmf`).
const OVMF_VARS: &str = "/usr/share/edk2/x64/OVMF_VARS.4m.fd";
/// Read-only UEFI code (Arch `edk2-ovmf`).
const OVMF_CODE: &str = "/usr/share/edk2/x64/OVMF_CODE.4m.fd";
/// Longest a ready image build may run, in seconds.
const BUILD_TIMEOUT_SECS: u32 = 1800;
/// Virtual size of the ready image disk; the base image has 2 GiB.
const ROOT_DISK_SIZE: &str = "8G";
const SECS_PER_DAY: u64 = 86_400;

/// One image of the data volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo {
    /// Archive date, `YYYY-MM-DD`.
    pub date: String,
    /// Provisioning version of a ready image (`<date>-v<N>.qcow2`); `None`
    /// for a base image or a legacy ready image without a version.
    pub version: Option<u32>,
    /// `base` or `ready`.
    pub kind: String,
    /// Location on the data volume.
    pub path: PathBuf,
}

/// What a ready image build is asked to produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildRequest {
    /// Date naming the ready image (`YYYY-MM-DD`): the pinned date, else today.
    pub date: String,
    /// Pacman mirror used as the only one during the upgrade (Arch archive of
    /// the pinned date); `None` keeps the image's own mirrors.
    pub mirror: Option<String>,
}

/// Builds a ready image; faked in tests, [`QemuBuilder`] in the lab.
pub trait ReadyBuilder {
    /// Build the ready image of `request` and return its path.
    fn build(&self, request: &BuildRequest) -> Result<PathBuf>;
}

/// Make sure a fresh ready image exists and return its path. One process at
/// a time downloads and builds: the others wait, then find the fresh image.
pub fn ensure_ready(
    paths: &Paths,
    cfg: &LabConfig,
    runner: &dyn Runner,
    clock: &dyn Clock,
) -> Result<PathBuf> {
    let _lock = limits::lock_image(paths)?;
    clean_build_dirs(paths);
    let builder = QemuBuilder { paths, runner };
    ensure_ready_with(paths, cfg, clock, &builder)
}

/// Remove the scratch directories of builds that died; call it holding the
/// image lock.
fn clean_build_dirs(paths: &Paths) {
    let Ok(entries) = fs::read_dir(paths.data()) else {
        return;
    };
    for entry in entries.filter_map(std::result::Result::ok) {
        if entry.file_name().to_string_lossy().starts_with("work-") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// [`ensure_ready`] with explicit paths and builder.
///
/// Only images of the current provisioning version ([`seed::VERSION`]) are
/// reused; others stay untouched until pruned. Without a pinned date, the newest ready image is kept while it is at most
/// `max_age_days` old (by `clock`), else a new one is built first. With a
/// pinned date the ready image of that date is built once and then reused.
/// A build is refused when it would exceed the disk limit; after a build the
/// images no VM uses any more are deleted ([`prune::purge`]).
pub fn ensure_ready_with(
    paths: &Paths,
    cfg: &LabConfig,
    clock: &dyn Clock,
    builder: &dyn ReadyBuilder,
) -> Result<PathBuf> {
    let request = match &cfg.image.date {
        Some(date) => {
            let existing = paths.ready_image(date);
            if existing.is_file() {
                return Ok(existing);
            }
            BuildRequest {
                date: date.clone(),
                mirror: Some(seed::archive_mirror(date)?),
            }
        }
        None => {
            if let Some(newest) = fresh_ready(paths, cfg, clock)? {
                return Ok(newest);
            }
            BuildRequest {
                date: date_string(clock.now()),
                mirror: None,
            }
        }
    };
    prune::check_refresh(paths, &cfg.limits)?;
    let built = builder.build(&request)?;
    if let Err(err) = prune::purge(paths, &built) {
        eprintln!("kailos-lab: cannot delete the unused images: {err}");
    }
    Ok(built)
}

/// The newest ready image when it is at most `max_age_days` old.
fn fresh_ready(paths: &Paths, cfg: &LabConfig, clock: &dyn Clock) -> Result<Option<PathBuf>> {
    let limit = Duration::from_secs(u64::from(cfg.image.max_age_days) * SECS_PER_DAY);
    let Some(newest) = newest_ready(paths)? else {
        return Ok(None);
    };
    Ok((age(&newest, clock)? <= limit).then_some(newest))
}

/// Newest ready image of the current provisioning, by modification time.
fn newest_ready(paths: &Paths) -> Result<Option<PathBuf>> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for info in list_kind(&paths.ready_dir(), "ready")? {
        if info.version != Some(seed::VERSION) {
            continue;
        }
        let modified = modified(&info.path)?;
        if best.as_ref().is_none_or(|(time, _)| modified > *time) {
            best = Some((modified, info.path));
        }
    }
    Ok(best.map(|(_, path)| path))
}

fn modified(path: &Path) -> Result<SystemTime> {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .map_err(|err| LabError::Env(format!("cannot stat {}: {err}", path.display())))
}

/// Age of a file by `clock`; a file from the future is age zero.
fn age(path: &Path, clock: &dyn Clock) -> Result<Duration> {
    Ok(clock
        .now()
        .duration_since(modified(path)?)
        .unwrap_or_default())
}

/// `YYYY-MM-DD` (UTC) of a point in time.
fn date_string(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = i64::try_from(secs / SECS_PER_DAY).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// List the images of the data volume (`KAILOS_LAB_DATA`).
pub fn list() -> Result<Vec<ImageInfo>> {
    list_in(&Paths::from_env())
}

/// [`list`] under explicit paths: base images, then ready images, by date.
pub fn list_in(paths: &Paths) -> Result<Vec<ImageInfo>> {
    let mut all = list_kind(&paths.base_dir(), "base")?;
    all.extend(list_kind(&paths.ready_dir(), "ready")?);
    Ok(all)
}

fn list_kind(dir: &Path, kind: &str) -> Result<Vec<ImageInfo>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(LabError::Env(format!(
                "cannot read {}: {err}",
                dir.display()
            )));
        }
    };
    let mut images: Vec<ImageInfo> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_name()?.to_str()?.strip_suffix(".qcow2")?;
            let (date, version) = split_version(stem, kind);
            Some(ImageInfo {
                date,
                version,
                kind: kind.to_string(),
                path,
            })
        })
        .collect();
    images.sort_by(|a, b| (&a.date, a.version).cmp(&(&b.date, b.version)));
    Ok(images)
}

/// Split a ready image stem `<date>-v<N>` into date and version; a stem
/// without a version (and any base image) keeps `None`.
fn split_version(stem: &str, kind: &str) -> (String, Option<u32>) {
    if kind == "ready"
        && let Some((date, version)) = stem.rsplit_once("-v")
        && let Ok(version) = version.parse()
    {
        return (date.to_string(), Some(version));
    }
    (stem.to_string(), None)
}

/// Side file of an image: `<image>.sha256`, `<image>.sig`, `<image>.part`, and the legacy `<image>.seed`.
pub(crate) fn side(image: &Path, extension: &str) -> PathBuf {
    let mut name = image.as_os_str().to_os_string();
    name.push(".");
    name.push(extension);
    PathBuf::from(name)
}

/// Verify a base image against its checksum and signature; it (and its side
/// files) is deleted when anything fails.
pub fn verify_base(path: &Path, runner: &dyn Runner) -> Result<()> {
    verify_base_with(path, &Path::new(REPO).join(KEY_FILE), runner)
}

/// [`verify_base`] with an explicit armored public key.
pub fn verify_base_with(path: &Path, key: &Path, runner: &dyn Runner) -> Result<()> {
    let result = check_checksum(path, runner).and_then(|()| check_signature(path, key, runner));
    if result.is_err() {
        remove_set(path);
    }
    result.map_err(|err| {
        LabError::Env(format!(
            "base image {} refused and deleted: {err}",
            path.display()
        ))
    })
}

fn check_checksum(path: &Path, runner: &dyn Runner) -> Result<()> {
    let published = fs::read_to_string(side(path, "sha256"))
        .map_err(|err| LabError::Env(format!("checksum file unreadable: {err}")))?;
    let expected = first_hash(&published)
        .ok_or_else(|| LabError::Env("published checksum is not a SHA256".into()))?;
    let out = run_ok(runner, "sha256sum", &[&path.to_string_lossy()])?;
    let actual = first_hash(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| LabError::Env("sha256sum printed no checksum".into()))?;
    if actual == expected {
        Ok(())
    } else {
        Err(LabError::Env("checksum mismatch".into()))
    }
}

/// First word of `text` when it is 64 hex digits, lowercased.
fn first_hash(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?;
    (word.len() == 64 && word.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| word.to_ascii_lowercase())
}

fn check_signature(path: &Path, key: &Path, runner: &dyn Runner) -> Result<()> {
    let keyring = dearmor(key, &path.with_file_name(".keyring"), runner)?;
    let sig = side(path, "sig");
    run_ok(
        runner,
        "gpgv",
        &[
            "--keyring",
            &keyring.to_string_lossy(),
            &sig.to_string_lossy(),
            &path.to_string_lossy(),
        ],
    )
    .map_err(|err| LabError::Env(format!("signature not accepted: {err}{}", key_hint(&err))))?;
    Ok(())
}

/// Advice appended to a refused signature when the cause is the signing key
/// (expired, revoked or unknown): the key file to refresh.
fn key_hint(err: &LabError) -> String {
    let text = err.to_string().to_ascii_lowercase();
    if [
        "expired",
        "revoked",
        "no public key",
        "can't check signature",
    ]
    .iter()
    .any(|word| text.contains(word))
    {
        format!("; the signing key looks expired or unknown: refresh {KEY_FILE}")
    } else {
        String::new()
    }
}

/// Turn the armored key into a keyring file `gpgv` reads; returns its path.
fn dearmor(key: &Path, dir: &Path, runner: &dyn Runner) -> Result<PathBuf> {
    let home = dir.join("gnupg");
    fs::create_dir_all(&home)
        .and_then(|()| fs::set_permissions(&home, fs::Permissions::from_mode(0o700)))
        .map_err(|err| LabError::Env(format!("cannot prepare {}: {err}", home.display())))?;
    let keyring = dir.join("arch-boxes.gpg");
    let _ = fs::remove_file(&keyring);
    run_ok(
        runner,
        "gpg",
        &[
            "--batch",
            "--homedir",
            &home.to_string_lossy(),
            "--dearmor",
            "-o",
            &keyring.to_string_lossy(),
            &key.to_string_lossy(),
        ],
    )?;
    Ok(keyring)
}

/// Run a program and turn a non-zero exit into an error carrying its stderr.
fn run_ok(runner: &dyn Runner, program: &str, args: &[&str]) -> Result<Output> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    let out = runner.run(program, &args)?;
    if out.status.success() {
        Ok(out)
    } else {
        Err(LabError::Env(format!(
            "`{program}` failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

/// Newest published image version, e.g. `20261215.640028`, from the index page.
fn newest_version(index: &str) -> Option<String> {
    index
        .split("href=\"v")
        .skip(1)
        .filter_map(|rest| rest.split_once("/\"").map(|(version, _)| version))
        .filter(|version| {
            version.split_once('.').is_some_and(|(day, build)| {
                day.len() == 8
                    && day.bytes().all(|b| b.is_ascii_digit())
                    && !build.is_empty()
                    && build.bytes().all(|b| b.is_ascii_digit())
            })
        })
        .max_by_key(|version| {
            let (day, build) = version.split_once('.').unwrap_or_default();
            (day.to_string(), build.parse::<u64>().unwrap_or(0))
        })
        .map(String::from)
}

/// `20261215.640028` to `2026-12-15`.
fn version_date(version: &str) -> String {
    format!("{}-{}-{}", &version[0..4], &version[4..6], &version[6..8])
}

/// Download the newest published base image (https only), verify it, and
/// return its path. Nothing is ever published unverified: the files land as
/// `*.part`, are checked, then renamed; an image already in place is reused
/// only when it passes the same checks again.
pub fn download_base(paths: &Paths, runner: &dyn Runner) -> Result<PathBuf> {
    let index = run_ok(runner, "curl", &curl_args(&format!("{IMAGES_URL}/"), None))?;
    let version = newest_version(&String::from_utf8_lossy(&index.stdout))
        .ok_or_else(|| LabError::Env("no image version found on the Arch mirror".into()))?;
    let target = paths.base_image(&version_date(&version));
    if target.is_file() {
        match verify_base(&target, runner) {
            Ok(()) => return Ok(target),
            Err(err) => eprintln!("kailos-lab: {err}; downloading it again"),
        }
    }
    fs::create_dir_all(paths.base_dir()).map_err(|err| {
        LabError::Env(format!(
            "cannot create {}: {err}",
            paths.base_dir().display()
        ))
    })?;
    let part = side(&target, "part");
    remove_set(&part);
    let remote = format!("{IMAGES_URL}/v{version}/Arch-Linux-x86_64-cloudimg-{version}.qcow2");
    for (url, file) in [
        (remote.clone(), part.clone()),
        (format!("{remote}.SHA256"), side(&part, "sha256")),
        (format!("{remote}.sig"), side(&part, "sig")),
    ] {
        if let Err(err) = run_ok(runner, "curl", &curl_args(&url, Some(&file))) {
            remove_set(&part);
            return Err(err);
        }
    }
    verify_base(&part, runner)?;
    publish_base(&part, &target)?;
    Ok(target)
}

/// An image file with its checksum and signature files.
fn image_set(image: &Path) -> [PathBuf; 3] {
    [
        image.to_path_buf(),
        side(image, "sha256"),
        side(image, "sig"),
    ]
}

fn remove_set(image: &Path) {
    for file in image_set(image) {
        let _ = fs::remove_file(file);
    }
}

/// Move a verified `*.part` set to its final names, the image last.
fn publish_base(part: &Path, target: &Path) -> Result<()> {
    let [image, sum, sig] = image_set(part);
    let [final_image, final_sum, final_sig] = image_set(target);
    let moved = fs::rename(&sum, &final_sum)
        .and_then(|()| fs::rename(&sig, &final_sig))
        .and_then(|()| fs::rename(&image, &final_image));
    moved.map_err(|err| {
        remove_set(part);
        remove_set(target);
        LabError::Env(format!("cannot publish {}: {err}", target.display()))
    })
}

fn curl_args<'a>(url: &'a str, output: Option<&'a Path>) -> Vec<&'a str> {
    let mut args = vec![
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--tlsv1.2",
        // No overall time limit (the image is big): give up on a silent or
        // crawling connection instead.
        "--connect-timeout",
        "30",
        "--speed-time",
        "60",
        "--speed-limit",
        "1024",
    ];
    if let Some(file) = output.and_then(Path::to_str) {
        args.extend(["--output", file]);
    }
    args.push(url);
    args
}

/// Private key of the `lab` user, created on first use under the data root.
pub fn ssh_key(paths: &Paths) -> PathBuf {
    paths.data().join("ssh/id_ed25519")
}

/// Create the lab SSH key pair when missing and return the public key line.
pub fn ensure_keypair(paths: &Paths, runner: &dyn Runner) -> Result<String> {
    let key = ssh_key(paths);
    if !key.is_file() {
        let dir = paths.data().join("ssh");
        fs::create_dir_all(&dir)
            .and_then(|()| fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)))
            .map_err(|err| LabError::Env(format!("cannot prepare {}: {err}", dir.display())))?;
        run_ok(
            runner,
            "ssh-keygen",
            &[
                "-q",
                "-t",
                "ed25519",
                "-N",
                "",
                "-C",
                "kailos-lab",
                "-f",
                &key.to_string_lossy(),
            ],
        )?;
    }
    let public = side(&key, "pub");
    let text = fs::read_to_string(&public)
        .map_err(|err| LabError::Env(format!("cannot read {}: {err}", public.display())))?;
    Ok(text.trim().to_string())
}

/// [`ReadyBuilder`] that boots the base image once with a cloud-init seed.
pub struct QemuBuilder<'a> {
    /// Layout of the data volume.
    pub paths: &'a Paths,
    /// Runs `curl`, `xorriso`, `qemu-img`, `qemu-system-x86_64`, ...
    pub runner: &'a dyn Runner,
}

impl ReadyBuilder for QemuBuilder<'_> {
    fn build(&self, request: &BuildRequest) -> Result<PathBuf> {
        let base = download_base(self.paths, self.runner)?;
        let work = self.paths.build_dir(std::process::id());
        let _ = fs::remove_dir_all(&work);
        fs::create_dir_all(&work)
            .map_err(|err| LabError::Env(format!("cannot create {}: {err}", work.display())))?;
        let built = self.provision(&base, &work, request);
        let kept = self.keep_serial_log(&work);
        let _ = fs::remove_dir_all(&work);
        built.map_err(|err| match (err, kept) {
            (LabError::Env(msg), Some(log)) => {
                LabError::Env(format!("{msg} (serial log of the build: {log})"))
            }
            (err, _) => err,
        })
    }
}

impl QemuBuilder<'_> {
    /// Copy the serial log of the build to the output directory before its
    /// scratch directory goes; returns its host path.
    fn keep_serial_log(&self, work: &Path) -> Option<String> {
        let from = work.join("serial.log");
        let to = self.paths.image_build_log();
        fs::create_dir_all(to.parent()?).ok()?;
        fs::copy(from, &to).ok()?;
        Some(self.paths.host_path(&to))
    }

    fn provision(&self, base: &Path, work: &Path, request: &BuildRequest) -> Result<PathBuf> {
        let spec = SeedSpec {
            ssh_pubkey: ensure_keypair(self.paths, self.runner)?,
            provision: Some(Provision {
                mirror: request.mirror.clone(),
                packages: seed::guest_packages(),
            }),
        };
        let iso = seed::build(work, &spec, self.runner)?;
        let disk = work.join("disk.qcow2");
        let (base_s, disk_s) = (base.to_string_lossy(), disk.to_string_lossy());
        run_ok(
            self.runner,
            "qemu-img",
            &[
                "create", "-q", "-f", "qcow2", "-F", "qcow2", "-b", &base_s, &disk_s,
            ],
        )?;
        // The base image is 2 GiB: cloud-init grows the root partition into
        // the extra space on this first boot, so a VM can install a desktop.
        run_ok(
            self.runner,
            "qemu-img",
            &["resize", "-q", &disk_s, ROOT_DISK_SIZE],
        )?;
        let vars = work.join("vars.fd");
        fs::copy(OVMF_VARS, &vars)
            .map_err(|err| LabError::Env(format!("cannot copy {OVMF_VARS}: {err}")))?;
        let serial = work.join("serial.log");
        let args = boot_args(&disk, &vars, &iso, &serial);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        run_build(self.runner, &args)?;
        check_marker(&serial)?;
        self.publish(&disk, &request.date)
    }

    /// Compress the built disk into the ready directory, read-only.
    fn publish(&self, disk: &Path, date: &str) -> Result<PathBuf> {
        let target = self.paths.ready_image(date);
        let partial = side(&target, "part");
        fs::create_dir_all(self.paths.ready_dir())
            .map_err(|err| LabError::Env(format!("cannot create ready directory: {err}")))?;
        run_ok(
            self.runner,
            "qemu-img",
            &[
                "convert",
                "-c",
                "-O",
                "qcow2",
                &disk.to_string_lossy(),
                &partial.to_string_lossy(),
            ],
        )?;
        if target.exists() {
            let _ = fs::remove_file(&partial);
            return Err(LabError::Env(format!(
                "ready image {} already exists and a VM may use it: delete it or wait for the next provisioning version",
                target.display()
            )));
        }
        fs::set_permissions(&partial, fs::Permissions::from_mode(0o444))
            .and_then(|()| fs::rename(&partial, &target))
            .map_err(|err| LabError::Env(format!("cannot publish {}: {err}", target.display())))?;
        Ok(target)
    }
}

/// Command line of the one-shot build VM: headless, user networking without
/// any port forward, UEFI, powered off by the guest. Replaceable by the
/// `qemu` module once it exposes a build profile.
fn boot_args(disk: &Path, vars: &Path, iso: &Path, serial: &Path) -> Vec<String> {
    let drives = [
        format!("if=pflash,format=raw,unit=0,readonly=on,file={OVMF_CODE}"),
        format!("if=pflash,format=raw,unit=1,file={}", vars.display()),
        format!("if=virtio,format=qcow2,file={}", disk.display()),
        format!(
            "if=virtio,format=raw,readonly=on,media=cdrom,file={}",
            iso.display()
        ),
    ];
    let mut args: Vec<String> = [
        "qemu-system-x86_64",
        "-machine",
        "q35,accel=kvm",
        "-cpu",
        "host",
        "-smp",
        "2",
        "-m",
        "2048",
        "-display",
        "none",
        "-no-reboot",
        "-netdev",
        "user,id=n0",
        "-device",
        "virtio-net-pci,netdev=n0",
        "-serial",
    ]
    .map(String::from)
    .to_vec();
    args.insert(0, BUILD_TIMEOUT_SECS.to_string());
    args.push(format!("file:{}", serial.display()));
    for drive in drives {
        args.extend(["-drive".to_string(), drive]);
    }
    args
}

/// Run the build VM under `timeout`; exit 124 means it ran too long.
fn run_build(runner: &dyn Runner, args: &[&str]) -> Result<()> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    let out = runner.run("timeout", &args)?;
    match out.status.code() {
        Some(0) => Ok(()),
        Some(124) => Err(LabError::Env(format!(
            "image build timed out after {BUILD_TIMEOUT_SECS} s"
        ))),
        _ => Err(LabError::Env(format!(
            "the image build VM failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    }
}

/// The provisioning script prints the marker on the serial console at its end.
fn check_marker(serial: &Path) -> Result<()> {
    let log = fs::read_to_string(serial).unwrap_or_default();
    if log.contains(seed::READY_MARKER) {
        Ok(())
    } else {
        Err(LabError::Env(
            "the ready image provisioning did not finish".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    // verifies: internal — image helpers (dates, index, build command)
    #[test]
    fn dates_are_civil_utc() {
        assert_eq!(date_string(UNIX_EPOCH), "1970-01-01");
        let t = UNIX_EPOCH + Duration::from_secs(1_798_675_200);
        assert_eq!(date_string(t), "2026-12-31");
        let leap = UNIX_EPOCH + Duration::from_secs(1_709_164_800);
        assert_eq!(date_string(leap), "2024-02-29");
    }

    // verifies: internal — image helpers (dates, index, build command)
    #[test]
    fn newest_version_is_picked_from_the_index() {
        let index = r#"<a href="../">../</a><a href="latest/">latest/</a>
            <a href="v20261101.620452/">x</a><a href="v20261215.640028/">y</a>
            <a href="v20261201.633489/">z</a>"#;
        assert_eq!(newest_version(index).as_deref(), Some("20261215.640028"));
        assert_eq!(version_date("20261215.640028"), "2026-12-15");
        assert_eq!(newest_version("<a href=\"v1/\">"), None);
    }

    // verifies: SPEC-0005/AC-11, SPEC-0005/AC-12
    #[test]
    fn boot_command_is_headless_without_port_forward() {
        let args = boot_args(
            Path::new("d"),
            Path::new("v"),
            Path::new("i"),
            Path::new("s"),
        );
        let line = args.join(" ");
        assert!(line.contains("-display none"));
        assert!(!line.contains("hostfwd"));
        assert!(!line.contains("virtfs"));
    }

    // verifies: internal — diagnosis of a failed image build (timeout, serial log)
    #[test]
    fn a_build_timeout_is_named_and_the_serial_log_is_kept() {
        use crate::exec::testing::FakeRunner;
        use crate::vm::testing::TempDir;

        let runner = FakeRunner::new();
        runner.push_failure(124, "");
        let err = run_build(&runner, &["1800", "qemu-system-x86_64"]).unwrap_err();
        assert!(err.to_string().contains("timed out after 1800 s"), "{err}");

        let dir = TempDir::new("build-log");
        let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
        let work = paths.build_dir(1);
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join("serial.log"), b"boot output").unwrap();
        let builder = QemuBuilder {
            paths: &paths,
            runner: &runner,
        };
        let shown = builder.keep_serial_log(&work).unwrap();
        assert_eq!(shown, "out/lab/image-build/serial.log");
        assert_eq!(fs::read(paths.image_build_log()).unwrap(), b"boot output");
    }
}
