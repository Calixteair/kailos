//! KVM check before anything is created (SPEC-0005/AC-13).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use kailos_lab::config::{LabConfig, Limits};
use kailos_lab::error::LabError;
use kailos_lab::exec::testing::{FakeClock, FakeRunner};
use kailos_lab::lab::{Lab, NewOptions};
use kailos_lab::paths::Paths;
use kailos_lab::vm::testing::{FakeProcs, TempDir};
use kailos_lab::vm::{Ctx, VmSpec};

// verifies: SPEC-0005/AC-13
#[test]
fn missing_kvm_creates_nothing() {
    let dir = TempDir::new("kvm-none");
    let data = dir.path().join("data");
    let paths = Paths::new(&data, dir.path().join("out"));
    let (runner, procs) = (FakeRunner::new(), FakeProcs::new());
    let mut ctx = Ctx::new(&paths, &runner, &procs);
    // A directory cannot be opened read-write: same failure as a locked device.
    for device in [dir.path().join("absent"), dir.path().to_path_buf()] {
        ctx.kvm_device = device;
        let spec = VmSpec {
            name: "a".into(),
            memory_mb: 512,
            cpus: 1,
        };
        let err = ctx
            .create(&spec, &dir.path().join("ready.qcow2"), &Limits::default())
            .unwrap_err();
        assert!(matches!(err, LabError::Kvm(_)), "{err}");
        assert_eq!(err.exit_code(), 125);
        assert!(err.to_string().contains("--device /dev/kvm"));
        assert!(!data.exists(), "nothing may be created");
        assert!(runner.calls().is_empty());
    }
}

// verifies: SPEC-0005/AC-13
#[test]
fn missing_kvm_stops_image_update_and_new_before_any_download() {
    let dir = TempDir::new("kvm-lab");
    let data = dir.path().join("data");
    let paths = Paths::new(&data, dir.path().join("out"));
    let (runner, procs) = (FakeRunner::new(), FakeProcs::new());
    let mut ctx = Ctx::new(&paths, &runner, &procs);
    ctx.kvm_device = dir.path().join("absent");
    let (cfg, clock) = (LabConfig::default(), FakeClock::at_unix(1_800_000_000));
    let lab = Lab {
        ctx,
        cfg: &cfg,
        clock: &clock,
    };
    let errors = [
        lab.update_image().unwrap_err(),
        lab.new_vm(&NewOptions::default()).unwrap_err(),
    ];
    for err in errors {
        assert!(matches!(err, LabError::Kvm(_)), "{err}");
        assert_eq!(err.exit_code(), 125);
    }
    assert!(runner.calls().is_empty(), "no curl, no qemu-img");
    assert!(!data.exists(), "nothing may be created");
}
