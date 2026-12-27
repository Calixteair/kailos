//! Resource limits (SPEC-0005/AC-17).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;
use std::thread;

use kailos_lab::config::Limits;
use kailos_lab::error::LabError;
use kailos_lab::exec::testing::FakeRunner;
use kailos_lab::limits::{self, Request};
use kailos_lab::paths::Paths;
use kailos_lab::vm::testing::{FakeProcs, TempDir};
use kailos_lab::vm::{Ctx, VmSpec};

const GIB: u64 = 1 << 30;

fn limit_name(err: LabError) -> String {
    match err {
        LabError::Limit { name, .. } => name,
        other => panic!("expected a limit error, got {other}"),
    }
}

fn setup(label: &str) -> (TempDir, Paths) {
    let dir = TempDir::new(label);
    std::fs::write(dir.path().join("kvm"), b"").unwrap();
    std::fs::write(dir.path().join("vars.fd"), b"").unwrap();
    std::fs::write(dir.path().join("ready.qcow2"), b"r").unwrap();
    let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
    (dir, paths)
}

fn create(dir: &Path, paths: &Paths, name: &str, limits: &Limits) -> Result<(), LabError> {
    let (runner, procs) = (FakeRunner::new(), FakeProcs::new());
    let mut ctx = Ctx::new(paths, &runner, &procs);
    ctx.kvm_device = dir.join("kvm");
    ctx.ovmf_vars = dir.join("vars.fd");
    let spec = VmSpec {
        name: name.into(),
        memory_mb: 1024,
        cpus: 1,
    };
    ctx.create(&spec, &dir.join("ready.qcow2"), limits)
        .map(|_| ())
}

fn write_data(path: &Path, mib: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![7u8; mib << 20]).unwrap();
}

// verifies: SPEC-0005/AC-17
#[test]
fn limit_is_named() {
    let (dir, paths) = setup("limits");
    let limits = Limits::default();
    for name in ["a", "b", "c"] {
        create(dir.path(), &paths, name, &limits).unwrap();
    }
    let err = create(dir.path(), &paths, "d", &limits).unwrap_err();
    assert_eq!(limit_name(err.clone()), "max_vms");
    assert_eq!(err.exit_code(), 125);

    let req = |memory_mb, cpus| Request {
        memory_mb,
        cpus,
        disk_bytes: 0,
    };
    let roomy = Limits {
        max_vms: 10,
        ..Limits::default()
    };
    assert_eq!(
        limit_name(limits::check(&roomy, &paths, &req(4097, 1)).unwrap_err()),
        "memory_mb"
    );
    assert_eq!(
        limit_name(limits::check(&roomy, &paths, &req(512, 5)).unwrap_err()),
        "cpus"
    );
    limits::check(&roomy, &paths, &req(4096, 4)).unwrap();
}

// verifies: SPEC-0005/AC-17
#[test]
fn disk_counts_images_snapshots_and_logs_by_allocated_size() {
    let (dir, paths) = setup("limits-disk");
    let limits = Limits {
        disk_gb: 1,
        ..Limits::default()
    };
    write_data(&paths.base_image("2026-12-01"), 1);
    write_data(&paths.snapshot("a", "s").unwrap(), 1);
    std::fs::create_dir_all(paths.vm_dir("a").unwrap()).unwrap();
    // A sparse disk with a huge virtual size costs nothing.
    let sparse = std::fs::File::create(paths.disk("a").unwrap()).unwrap();
    sparse.set_len(50 * GIB).unwrap();
    let used = limits::disk_usage(paths.data()).unwrap();
    assert!((2 << 20..3 << 20).contains(&used), "{used}");

    let ask = |disk_bytes| Request {
        memory_mb: 512,
        cpus: 1,
        disk_bytes,
    };
    let err = limits::check(&limits, &paths, &ask(GIB - (1 << 20))).unwrap_err();
    assert_eq!(limit_name(err), "disk_gb");
    limits::check(&limits, &paths, &ask(GIB - (4 << 20))).unwrap();
    // The same budget refuses a whole create through the VM path.
    write_data(&paths.ready_image("2026-12-01"), 600);
    let err = create(dir.path(), &paths, "z", &limits).unwrap_err();
    assert_eq!(limit_name(err), "disk_gb");
}

// verifies: SPEC-0005/AC-17
#[test]
fn concurrent_creates_never_exceed_max_vms() {
    let (dir, paths) = setup("limits-race");
    let (dir_path, paths) = (Arc::new(dir.path().to_path_buf()), Arc::new(paths));
    let results: Vec<_> = (0..8)
        .map(|i| {
            let (dir_path, paths) = (Arc::clone(&dir_path), Arc::clone(&paths));
            thread::spawn(move || create(&dir_path, &paths, &format!("vm{i}"), &Limits::default()))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    let created = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(created, 3);
    for refused in results.into_iter().filter_map(Result::err) {
        assert_eq!(limit_name(refused), "max_vms");
    }
    assert_eq!(limits::vm_count(&paths).unwrap(), 3);
}
