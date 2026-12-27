//! Images: verification of downloads, rebuild policy, pinned archive date.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use kailos_lab::config::LabConfig;
use kailos_lab::error::{LabError, Result};
use kailos_lab::exec::Runner;
use kailos_lab::exec::testing::{FakeClock, FakeRunner, output};
use kailos_lab::image::{self, BuildRequest, ReadyBuilder};
use kailos_lab::paths::Paths;
use kailos_lab::seed::{self, Provision, SeedSpec};

const HASH: &str = "3de1de012f79d1a1f7b06be245563f37074f02502361016419e3dcb35e64cb29";
const NOW: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

/// A scratch data root removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kailos-lab-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn paths(&self) -> Paths {
        Paths::new(self.0.join("data"), self.0.join("out"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Downloaded base image with its checksum and signature files.
fn downloaded_base(paths: &Paths) -> PathBuf {
    let image = paths.base_image("2026-12-15");
    fs::create_dir_all(paths.base_dir()).unwrap();
    fs::write(&image, b"qcow2").unwrap();
    fs::write(
        format!("{}.sha256", image.display()),
        format!("{HASH}  image\n"),
    )
    .unwrap();
    fs::write(format!("{}.sig", image.display()), b"sig").unwrap();
    image
}

fn side_files(image: &Path) -> [PathBuf; 3] {
    [
        image.to_path_buf(),
        format!("{}.sha256", image.display()).into(),
        format!("{}.sig", image.display()).into(),
    ]
}

/// Script `sha256sum` (output `checksum`), then `gpg`, then `gpgv` (exit `gpgv`).
fn fake_tools(checksum: &str, gpgv: i32) -> FakeRunner {
    let runner = FakeRunner::new();
    runner.push_stdout(&format!("{checksum}  image\n"));
    runner.push_stdout("");
    if gpgv == 0 {
        runner.push_stdout("");
    } else {
        runner.push_failure(gpgv, "gpgv: verification failed");
    }
    runner
}

struct FakeBuilder {
    paths: Paths,
    requests: RefCell<Vec<BuildRequest>>,
}

impl FakeBuilder {
    fn new(paths: &Paths) -> Self {
        Self {
            paths: paths.clone(),
            requests: RefCell::default(),
        }
    }
}

impl ReadyBuilder for FakeBuilder {
    fn build(&self, request: &BuildRequest) -> Result<PathBuf> {
        self.requests.borrow_mut().push(request.clone());
        let path = self.paths.ready_image(&request.date);
        fs::create_dir_all(self.paths.ready_dir()).unwrap();
        fs::write(&path, b"ready").unwrap();
        Ok(path)
    }
}

/// A ready image last modified `age_days` before the fake clock.
fn ready_aged(paths: &Paths, date: &str, age_days: u64) -> PathBuf {
    let path = paths.ready_image(date);
    fs::create_dir_all(paths.ready_dir()).unwrap();
    fs::write(&path, b"ready").unwrap();
    let mtime = std::time::UNIX_EPOCH + Duration::from_secs(NOW - age_days * DAY);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    path
}

// verifies: SPEC-0005/AC-2
#[test]
fn tampered_image_is_deleted() {
    let key = Path::new("key.asc");
    let cases = [
        ("wrong checksum", "0".repeat(64), 0),
        ("wrong signature", HASH.to_string(), 1),
        ("unknown key", HASH.to_string(), 2),
    ];
    for (name, checksum, gpgv) in cases {
        let scratch = Scratch::new("tampered");
        let image = downloaded_base(&scratch.paths());
        let runner = fake_tools(&checksum, gpgv);
        let err = image::verify_base_with(&image, key, &runner).unwrap_err();
        assert!(matches!(err, LabError::Env(_)), "{name}: {err}");
        assert_eq!(err.exit_code(), 125, "{name}");
        for file in side_files(&image) {
            assert!(!file.exists(), "{name}: {} kept", file.display());
        }
    }
}

// verifies: SPEC-0005/AC-2
#[test]
fn missing_checksum_file_deletes_the_image() {
    let scratch = Scratch::new("nosum");
    let image = downloaded_base(&scratch.paths());
    fs::remove_file(format!("{}.sha256", image.display())).unwrap();
    let runner = fake_tools(HASH, 0);
    assert!(image::verify_base_with(&image, Path::new("key.asc"), &runner).is_err());
    assert!(!image.exists());
    assert!(image::verify_base_with(&image, Path::new("key.asc"), &runner).is_err());
}

// verifies: SPEC-0005/AC-2
#[test]
fn good_image_is_kept() {
    let scratch = Scratch::new("good");
    let image = downloaded_base(&scratch.paths());
    let runner = fake_tools(&HASH.to_uppercase(), 0);
    image::verify_base_with(&image, Path::new("key.asc"), &runner).unwrap();
    assert!(side_files(&image).iter().all(|file| file.exists()));
    let programs: Vec<_> = runner.calls().into_iter().map(|c| c.program).collect();
    assert_eq!(programs, ["sha256sum", "gpg", "gpgv"]);
}

// verifies: SPEC-0005/AC-15
#[test]
fn old_image_is_rebuilt_first() {
    let cfg = LabConfig::default();
    let clock = FakeClock::at_unix(NOW);

    let old = Scratch::new("old");
    let paths = old.paths();
    let stale = ready_aged(&paths, "2026-01-01", 8);
    // A VM still runs on it: it must stay until that VM is removed.
    fs::create_dir_all(paths.vm_dir("a").unwrap()).unwrap();
    let meta = format!(
        r#"{{"name":"a","memory_mb":512,"cpus":1,"ssh_port":2200,"ready_image":{:?}}}"#,
        stale.display().to_string()
    );
    fs::write(paths.meta("a").unwrap(), meta).unwrap();
    let builder = FakeBuilder::new(&paths);
    let ready = image::ensure_ready_with(&paths, &cfg, &clock, &builder).unwrap();
    assert_eq!(builder.requests.borrow().len(), 1);
    assert_ne!(ready, stale);
    assert!(ready.is_file());
    assert!(stale.is_file(), "a VM still uses the previous ready image");

    let fresh = Scratch::new("fresh");
    let paths = fresh.paths();
    let recent = ready_aged(&paths, "2026-01-01", 6);
    let builder = FakeBuilder::new(&paths);
    let ready = image::ensure_ready_with(&paths, &cfg, &clock, &builder).unwrap();
    assert!(builder.requests.borrow().is_empty());
    assert_eq!(ready, recent);
}

// verifies: SPEC-0005/AC-15
#[test]
fn missing_ready_image_is_built() {
    let scratch = Scratch::new("none");
    let paths = scratch.paths();
    let builder = FakeBuilder::new(&paths);
    let clock = FakeClock::at_unix(NOW);
    image::ensure_ready_with(&paths, &LabConfig::default(), &clock, &builder).unwrap();
    let requests = builder.requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].date, "2027-01-15");
    assert_eq!(requests[0].mirror, None);
}

// verifies: SPEC-0005/AC-16
#[test]
fn pinned_date_uses_the_archive() {
    let scratch = Scratch::new("pinned");
    let paths = scratch.paths();
    let cfg = LabConfig::parse("[image]\ndate = \"2026-12-01\"").unwrap();
    let builder = FakeBuilder::new(&paths);
    let clock = FakeClock::at_unix(NOW);
    let ready = image::ensure_ready_with(&paths, &cfg, &clock, &builder).unwrap();
    assert_eq!(ready, paths.ready_image("2026-12-01"));
    let mirror = "https://archive.archlinux.org/repos/2026/12/01/$repo/os/$arch";
    let requests = builder.requests.borrow();
    assert_eq!(requests[0].mirror.as_deref(), Some(mirror));

    // The seed carries that archive as the only mirror of the upgrade.
    let spec = SeedSpec {
        ssh_pubkey: "ssh-ed25519 AAAA lab".into(),
        provision: Some(Provision {
            mirror: requests[0].mirror.clone(),
            packages: seed::guest_packages(),
        }),
    };
    let text = seed::user_data(&spec).unwrap();
    assert!(text.contains("archive.archlinux.org/repos/2026/12/01/"));
    assert!(text.contains("mirrorlist"));
    assert!(text.contains("-Syyuu"));
    assert_eq!(text.matches("Server =").count(), 1);

    // A built pinned image is reused, whatever its age.
    let again = FakeBuilder::new(&paths);
    clock.advance(Duration::from_secs(30 * DAY));
    image::ensure_ready_with(&paths, &cfg, &clock, &again).unwrap();
    assert!(again.requests.borrow().is_empty());
}

// verifies: SPEC-0005/AC-16
#[test]
fn unpinned_seed_keeps_the_image_mirrors() {
    let spec = SeedSpec {
        ssh_pubkey: "ssh-ed25519 AAAA lab".into(),
        provision: Some(Provision {
            mirror: None,
            packages: seed::guest_packages(),
        }),
    };
    let text = seed::user_data(&spec).unwrap();
    assert!(!text.contains("mirrorlist"));
    assert!(text.contains("pacman -Syu "));
    assert!(text.contains("poweroff"));
}

// verifies: internal — image listing
#[test]
fn list_reports_base_and_ready_images() {
    let scratch = Scratch::new("list");
    let paths = scratch.paths();
    assert!(image::list_in(&paths).unwrap().is_empty());
    downloaded_base(&paths);
    ready_aged(&paths, "2026-12-20", 1);
    let images = image::list_in(&paths).unwrap();
    let summary: Vec<_> = images
        .iter()
        .map(|i| (i.kind.as_str(), i.date.as_str(), i.version))
        .collect();
    assert_eq!(
        summary,
        [
            ("base", "2026-12-15", None),
            ("ready", "2026-12-20", Some(seed::VERSION))
        ]
    );
}

/// A mirror and the tools around it: `curl` writes what `--output` names
/// (and fails on the URL ending with `fail_on`, after a partial write),
/// `sha256sum` prints the next scripted checksum, `gpgv` answers `gpgv`.
struct Mirror {
    checksums: RefCell<VecDeque<String>>,
    fail_on: Option<&'static str>,
    gpgv: i32,
    calls: RefCell<Vec<String>>,
}

impl Mirror {
    fn new(checksums: &[&str]) -> Self {
        Self {
            checksums: RefCell::new(checksums.iter().map(|c| (*c).to_string()).collect()),
            fail_on: None,
            gpgv: 0,
            calls: RefCell::default(),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    fn curl(&self, args: &[String]) -> Output {
        let url = args.last().expect("url");
        let Some(at) = args.iter().position(|a| a == "--output") else {
            let index = "<a href=\"v20261215.640028/\">v20261215.640028/</a>";
            return output(0, index, "");
        };
        let file = &args[at + 1];
        if self.fail_on.is_some_and(|end| url.ends_with(end)) {
            fs::write(file, b"partial").unwrap();
            return output(18, "", "transfer closed");
        }
        let body: &[u8] = if url.ends_with(".SHA256") {
            format!("{HASH}  image\n").leak().as_bytes()
        } else if url.ends_with(".sig") {
            b"sig"
        } else {
            b"qcow2"
        };
        fs::write(file, body).unwrap();
        output(0, "", "")
    }
}

impl Runner for Mirror {
    fn run(&self, program: &str, args: &[String]) -> Result<Output> {
        self.calls.borrow_mut().push(program.to_string());
        Ok(match program {
            "curl" => self.curl(args),
            "sha256sum" => {
                let sum = self.checksums.borrow_mut().pop_front().unwrap_or_default();
                output(0, &format!("{sum}  image\n"), "")
            }
            "gpgv" if self.gpgv != 0 => output(self.gpgv, "", "gpgv: bad signature"),
            _ => output(0, "", ""),
        })
    }
}

/// Everything under the base directory except the keyring work directory.
fn base_files(paths: &Paths) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(paths.base_dir())
        .map(|dir| {
            dir.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|name| name != ".keyring")
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

// verifies: SPEC-0005/AC-2
#[test]
fn a_verified_download_is_published_whole() {
    let scratch = Scratch::new("dl-good");
    let paths = scratch.paths();
    let mirror = Mirror::new(&[HASH]);
    let target = image::download_base(&paths, &mirror).unwrap();
    assert_eq!(target, paths.base_image("2026-12-15"));
    assert_eq!(fs::read(&target).unwrap(), b"qcow2");
    assert_eq!(base_files(&paths).len(), 3, "image, checksum, signature");
    assert!(
        base_files(&paths)
            .iter()
            .all(|name| !name.contains(".part"))
    );
}

// verifies: SPEC-0005/AC-2
#[test]
fn a_tampered_download_is_deleted_and_never_published() {
    let scratch = Scratch::new("dl-tampered");
    let paths = scratch.paths();
    let mirror = Mirror::new(&[&"0".repeat(64)]);
    let err = image::download_base(&paths, &mirror).unwrap_err();
    assert_eq!(err.exit_code(), 125);
    assert!(base_files(&paths).is_empty(), "{:?}", base_files(&paths));
}

// verifies: SPEC-0005/AC-2
#[test]
fn an_interrupted_download_leaves_nothing_to_reuse() {
    for fail_on in [".qcow2", ".SHA256", ".sig"] {
        let scratch = Scratch::new("dl-cut");
        let paths = scratch.paths();
        let mut mirror = Mirror::new(&[HASH]);
        mirror.fail_on = Some(fail_on);
        assert!(image::download_base(&paths, &mirror).is_err(), "{fail_on}");
        assert!(base_files(&paths).is_empty(), "{fail_on}");
        assert!(!mirror.calls().contains(&"sha256sum".to_string()));
    }
}

// verifies: SPEC-0005/AC-2
#[test]
fn an_orphan_part_file_is_never_used() {
    let scratch = Scratch::new("dl-orphan");
    let paths = scratch.paths();
    fs::create_dir_all(paths.base_dir()).unwrap();
    let part = format!("{}.part", paths.base_image("2026-12-15").display());
    fs::write(&part, b"orphan").unwrap();
    let mut mirror = Mirror::new(&[HASH]);
    mirror.fail_on = Some(".qcow2");
    assert!(image::download_base(&paths, &mirror).is_err());
    assert!(base_files(&paths).is_empty());
}

// verifies: SPEC-0005/AC-2
#[test]
fn an_existing_base_is_reused_only_when_it_verifies_again() {
    let scratch = Scratch::new("dl-reuse");
    let paths = scratch.paths();
    let good = downloaded_base(&paths);
    let mirror = Mirror::new(&[HASH]);
    assert_eq!(image::download_base(&paths, &mirror).unwrap(), good);
    assert!(
        !mirror.calls().iter().skip(1).any(|c| c == "curl"),
        "no download"
    );

    // A tampered file in place is deleted and replaced by a fresh download.
    fs::write(&good, b"tampered").unwrap();
    let mirror = Mirror::new(&[&"0".repeat(64), HASH]);
    assert_eq!(image::download_base(&paths, &mirror).unwrap(), good);
    assert_eq!(fs::read(&good).unwrap(), b"qcow2");
}

// verifies: SPEC-0005/AC-2
#[test]
fn an_expired_signing_key_names_the_key_file_to_refresh() {
    let scratch = Scratch::new("expired");
    let image = downloaded_base(&scratch.paths());
    let runner = FakeRunner::new();
    runner.push_stdout(&format!("{HASH}  image\n"));
    runner.push_stdout("");
    runner.push_failure(2, "gpgv: Note: signature key 7E2E expired Fri 28 May 2027");
    let err = image::verify_base_with(&image, Path::new("key.asc"), &runner).unwrap_err();
    assert!(err.to_string().contains("lab/keys/arch-boxes.asc"), "{err}");
}

// verifies: SPEC-0005/AC-15
#[test]
fn a_new_ready_image_replaces_the_unused_old_ones() {
    let scratch = Scratch::new("purge");
    let paths = scratch.paths();
    let old = ready_aged(&paths, "2026-01-01", 30);
    let builder = FakeBuilder::new(&paths);
    let clock = FakeClock::at_unix(NOW);
    let ready = image::ensure_ready_with(&paths, &LabConfig::default(), &clock, &builder).unwrap();
    assert!(ready.is_file());
    assert!(!old.exists(), "no VM uses it any more");
}

// verifies: SPEC-0005/AC-15
#[test]
fn only_one_build_runs_at_a_time_and_dead_builds_are_cleaned() {
    let scratch = Scratch::new("lock");
    let paths = scratch.paths();
    let stale = paths.build_dir(1);
    fs::create_dir_all(&stale).unwrap();
    let runner = FakeRunner::new();
    let clock = FakeClock::at_unix(NOW);
    // The mirror index is empty: the build fails after the lock is taken.
    let result = image::ensure_ready(&paths, &LabConfig::default(), &runner, &clock);
    assert!(result.is_err());
    assert!(paths.image_lock().is_file());
    assert!(!stale.exists());
}

/// A ready image of `date` provisioned with another version (`None`: legacy
/// name without a version), with a legacy `.seed` side file.
fn other_version(paths: &Paths, date: &str, version: Option<u32>) -> PathBuf {
    let path = match version {
        Some(v) => paths.ready_image_version(date, v),
        None => paths.ready_dir().join(format!("{date}.qcow2")),
    };
    fs::create_dir_all(paths.ready_dir()).unwrap();
    fs::write(&path, b"old").unwrap();
    fs::write(format!("{}.seed", path.display()), "1\n").unwrap();
    path
}

// verifies: SPEC-0006/AC-5
#[test]
fn a_ready_image_of_another_provisioning_version_is_rebuilt() {
    let clock = FakeClock::at_unix(NOW);
    let cfg = LabConfig::default();
    for (name, version) in [("none", None), ("old", Some(seed::VERSION - 1))] {
        let scratch = Scratch::new("seed-stale");
        let paths = scratch.paths();
        let stale = other_version(&paths, "2026-12-30", version);
        let builder = FakeBuilder::new(&paths);
        let ready = image::ensure_ready_with(&paths, &cfg, &clock, &builder).unwrap();
        assert_eq!(builder.requests.borrow().len(), 1, "{name}: rebuilt");
        assert_ne!(ready, stale, "{name}");
        assert!(!stale.exists(), "{name}: unused old image pruned");
        assert!(
            !Path::new(&format!("{}.seed", stale.display())).exists(),
            "{name}: its legacy side file too"
        );
    }
}

// verifies: SPEC-0006/AC-5
#[test]
fn a_ready_image_used_by_a_vm_is_never_rebuilt_in_place() {
    let scratch = Scratch::new("seed-used");
    let paths = scratch.paths();
    let old = other_version(&paths, "2026-12-01", Some(seed::VERSION - 1));
    fs::create_dir_all(paths.vm_dir("a").unwrap()).unwrap();
    let meta = format!(
        r#"{{"name":"a","memory_mb":512,"cpus":1,"ssh_port":2200,"ready_image":{:?}}}"#,
        old.display().to_string()
    );
    fs::write(paths.meta("a").unwrap(), meta).unwrap();
    let cfg = LabConfig::parse("[image]\ndate = \"2026-12-01\"").unwrap();
    let builder = FakeBuilder::new(&paths);
    let clock = FakeClock::at_unix(NOW);
    let new = image::ensure_ready_with(&paths, &cfg, &clock, &builder).unwrap();
    assert_eq!(builder.requests.borrow().len(), 1, "pinned date rebuilt");
    assert_ne!(new, old);
    assert!(
        new.to_string_lossy()
            .ends_with(&format!("2026-12-01-v{}.qcow2", seed::VERSION))
    );
    assert_eq!(
        fs::read(&old).unwrap(),
        b"old",
        "the used image is untouched"
    );
}

// verifies: SPEC-0006/AC-5
#[test]
fn a_current_ready_image_is_reused_and_a_pinned_one_too() {
    let clock = FakeClock::at_unix(NOW);
    let scratch = Scratch::new("seed-current");
    let paths = scratch.paths();
    let current = ready_aged(&paths, "2026-12-30", 1);
    let builder = FakeBuilder::new(&paths);
    let ready = image::ensure_ready_with(&paths, &LabConfig::default(), &clock, &builder).unwrap();
    assert_eq!(ready, current);
    assert!(builder.requests.borrow().is_empty());

    let cfg = LabConfig::parse("[image]\ndate = \"2026-12-30\"").unwrap();
    let ready = image::ensure_ready_with(&paths, &cfg, &clock, &builder).unwrap();
    assert_eq!(ready, current);
    assert!(builder.requests.borrow().is_empty());
}
