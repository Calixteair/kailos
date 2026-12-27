//! Snapshots as disk overlays, taken with the VM stopped (AC-7).
//!
//! Invariant: the backing file of a VM disk and of every snapshot is the ready
//! image, never another overlay. `save` stores what differs from the ready
//! image; `restore` converts the snapshot into a new disk the same way, so the
//! snapshot itself is never written and a later `save` sees the whole history.

use std::path::Path;

use crate::error::{LabError, Result};
use crate::exec::Runner;
use crate::vm::Ctx;
use crate::vm::meta::Meta;

/// Arguments of `qemu-img convert`: the differences of `disk` against `ready`,
/// written to `dest` with `ready` as its only backing file. Used to save a
/// disk as a snapshot and to restore a snapshot as a disk.
pub fn convert_args(ready: &Path, disk: &Path, dest: &Path) -> Vec<String> {
    let mut args: Vec<String> = ["convert", "-f", "qcow2", "-O", "qcow2", "-B"]
        .map(String::from)
        .to_vec();
    args.push(ready.display().to_string());
    args.extend(["-F", "qcow2"].map(String::from));
    args.push(disk.display().to_string());
    args.push(dest.display().to_string());
    args
}

fn run_img(runner: &dyn Runner, args: &[String]) -> Result<()> {
    let out = runner.run("qemu-img", args)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(LabError::Env(format!(
            "qemu-img failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

fn io_err(what: &str, err: std::io::Error) -> LabError {
    LabError::Env(format!("{what}: {err}"))
}

/// Save a snapshot of a stopped VM; an existing snapshot is never replaced.
pub fn save(ctx: &Ctx, vm: &str, snap: &str) -> Result<()> {
    let meta = ctx.stopped_meta(vm)?;
    let dest = ctx.paths.snapshot(vm, snap)?;
    if dest.exists() {
        return Err(LabError::Usage(format!(
            "snapshot `{snap}` of `{vm}` already exists"
        )));
    }
    let dir = ctx.paths.snaps_dir(vm)?;
    std::fs::create_dir_all(&dir).map_err(|e| io_err("cannot create snaps dir", e))?;
    let tmp = dir.join(format!("{snap}.tmp"));
    let result = run_img(
        ctx.runner,
        &convert_args(&meta.ready_image, &ctx.paths.disk(vm)?, &tmp),
    )
    .and_then(|()| std::fs::rename(&tmp, &dest).map_err(|e| io_err("cannot store snapshot", e)));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Restore a snapshot of a stopped VM: later changes disappear. The new disk
/// is a copy of the snapshot backed by the ready image.
pub fn restore(ctx: &Ctx, vm: &str, snap: &str) -> Result<()> {
    let meta = ctx.stopped_meta(vm)?;
    let src = ctx.paths.snapshot(vm, snap)?;
    if !src.is_file() {
        return Err(LabError::NotFound(format!("snapshot `{snap}` of `{vm}`")));
    }
    let disk = ctx.paths.disk(vm)?;
    let tmp = disk.with_extension("qcow2.new");
    let _ = std::fs::remove_file(&tmp);
    run_img(ctx.runner, &convert_args(&meta.ready_image, &src, &tmp))?;
    std::fs::rename(&tmp, &disk).map_err(|e| io_err("cannot replace the disk", e))
}

/// List the snapshots of a VM, sorted.
pub fn list(ctx: &Ctx, vm: &str) -> Result<Vec<String>> {
    Meta::read(&ctx.paths.meta(vm)?).map_err(|_| LabError::NotFound(format!("VM `{vm}`")))?;
    let Ok(entries) = std::fs::read_dir(ctx.paths.snaps_dir(vm)?) else {
        return Ok(Vec::new());
    };
    let mut names: Vec<String> = entries
        .filter_map(std::result::Result::ok)
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            file.strip_suffix(".qcow2").map(String::from)
        })
        .collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::config::Limits;
    use crate::paths::Paths;
    use crate::vm::VmSpec;
    use crate::vm::testing::{FakeProcs, TempDir};

    /// A `qemu-img` that creates its last argument, like the real one, and
    /// remembers its calls.
    #[derive(Default)]
    struct Touch {
        calls: RefCell<Vec<Vec<String>>>,
    }

    impl crate::exec::Runner for Touch {
        fn run(&self, _program: &str, args: &[String]) -> Result<std::process::Output> {
            self.calls.borrow_mut().push(args.to_vec());
            if let Some(dest) = args.last() {
                std::fs::write(dest, b"img").map_err(|e| io_err("touch", e))?;
            }
            Ok(crate::exec::testing::output(0, "", ""))
        }
    }

    /// A context with one stopped VM `a` on a ready image.
    fn ctx_with_vm<'a>(
        dir: &TempDir,
        paths: &'a Paths,
        runner: &'a Touch,
        procs: &'a FakeProcs,
    ) -> Ctx<'a> {
        std::fs::write(dir.path().join("kvm"), b"").unwrap();
        std::fs::write(dir.path().join("vars.fd"), b"").unwrap();
        std::fs::write(dir.path().join("ready.qcow2"), b"r").unwrap();
        let mut ctx = Ctx::new(paths, runner, procs);
        ctx.kvm_device = dir.path().join("kvm");
        ctx.ovmf_vars = dir.path().join("vars.fd");
        let spec = VmSpec {
            name: "a".into(),
            memory_mb: 512,
            cpus: 1,
        };
        ctx.create(&spec, &dir.path().join("ready.qcow2"), &Limits::default())
            .unwrap();
        ctx
    }

    // verifies: SPEC-0005/AC-7
    #[test]
    fn snapshot_arguments_diff_against_ready() {
        let args = convert_args(
            Path::new("/d/ready.qcow2"),
            Path::new("/d/vms/a/disk.qcow2"),
            Path::new("/d/vms/a/snaps/s.tmp"),
        );
        assert_eq!(&args[..6], ["convert", "-f", "qcow2", "-O", "qcow2", "-B"]);
        assert_eq!(args[6], "/d/ready.qcow2");
        assert_eq!(args.last().unwrap(), "/d/vms/a/snaps/s.tmp");
    }

    // verifies: SPEC-0005/AC-7
    #[test]
    fn restore_copies_the_snapshot_onto_the_ready_image() {
        let dir = TempDir::new("snap-restore");
        let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
        let (runner, procs) = (Touch::default(), FakeProcs::new());
        let ctx = ctx_with_vm(&dir, &paths, &runner, &procs);
        save(&ctx, "a", "s").unwrap();
        restore(&ctx, "a", "s").unwrap();
        let calls = runner.calls.borrow();
        let ready = dir.path().join("ready.qcow2");
        let snapshot = paths.snapshot("a", "s").unwrap();
        let tmp = paths.disk("a").unwrap().with_extension("qcow2.new");
        // create (the VM overlay), convert (save), convert (restore)
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[2], convert_args(&ready, &snapshot, &tmp));
        assert!(paths.disk("a").unwrap().is_file());
        assert!(!tmp.exists(), "renamed over the disk");
    }

    // verifies: SPEC-0005/AC-7
    #[test]
    fn save_restore_list_on_a_stopped_vm_only() {
        let dir = TempDir::new("snap");
        let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
        let (runner, procs) = (Touch::default(), FakeProcs::new().with_alive(5));
        let ctx = ctx_with_vm(&dir, &paths, &runner, &procs);
        assert!(matches!(
            restore(&ctx, "a", "s"),
            Err(LabError::NotFound(_))
        ));
        save(&ctx, "a", "s").unwrap();
        assert_eq!(list(&ctx, "a").unwrap(), ["s"]);
        assert!(matches!(save(&ctx, "a", "s"), Err(LabError::Usage(_))));
        restore(&ctx, "a", "s").unwrap();
        assert!(paths.disk("a").unwrap().is_file());
        std::fs::write(paths.pid_file("a").unwrap(), "5").unwrap();
        assert!(matches!(save(&ctx, "a", "t"), Err(LabError::Usage(_))));
    }
}
