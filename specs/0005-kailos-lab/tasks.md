---
spec: SPEC-0005
updated: 2026-12-27
---

# Tasks — SPEC-0005

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

`cargo` commands run in the check image: `tools/dev/run.sh cargo …`. Batches marked KVM need a machine with `/dev/kvm`.

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `crates/kailos-lab/Cargo.toml`, `crates/kailos-lab/src/{lib,main,error,report,config,paths,exec}.rs`, stub files of every other module, `Cargo.lock`, `lab/lab.toml` | — (contract) | `tools/dev/run.sh cargo clippy -p kailos-lab --all-targets -- -D warnings && tools/dev/run.sh cargo test -p kailos-lab` | todo |
| B2 | 1 | `tools/lab/Containerfile`, `tools/lab/run.sh`, `tests/lab/*.bats`, `justfile`, `.gitignore` | AC-12 (wrapper), AC-13 (wrapper), AC-14 | `tools/dev/run.sh bats tests/lab/` | todo |
| B3 | 2 | `crates/kailos-lab/src/{qemu,qmp}.rs`, `crates/kailos-lab/tests/qmp.rs` | AC-5, AC-6, AC-11, AC-12 (command line) | `tools/dev/run.sh cargo test -p kailos-lab -- qemu qmp` | todo |
| B4 | 2 | `crates/kailos-lab/src/{image,seed}.rs`, `crates/kailos-lab/tests/image.rs`, `lab/keys/arch-boxes.asc` | AC-2, AC-15, AC-16 | `tools/dev/run.sh cargo test -p kailos-lab --test image` | todo |
| B5 | 2 | `crates/kailos-lab/src/{vm,limits,snap,kvm}.rs`, `crates/kailos-lab/tests/{limits,kvm}.rs` | AC-3, AC-7, AC-10, AC-13, AC-17 | `tools/dev/run.sh cargo test -p kailos-lab --test limits --test kvm` | todo |
| B6 | 3 | `crates/kailos-lab/src/{cli,guest,scenario}.rs`, `crates/kailos-lab/tests/{scenario,json}.rs`, `lab/scenarios/smoke.toml`, `lab/tests/*.bats` | AC-1, AC-4, AC-8, AC-9, AC-18 | `tools/dev/run.sh cargo test -p kailos-lab && just lab-test` (KVM) | todo |
| B7 | 4 | `docs/decisions/0008-*.md`, `docs/architecture/lab.md`, `docs/architecture/README.md`, `lab/README.md`, `CHANGELOG.md`, `docs/traceability.md`, `specs/0005-kailos-lab/*` | all (verification run) | `just ci-local && just lab-test` (KVM) | todo |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

- B1 writes every module of the crate as a stub with the signatures below, returning `LabError::Env("not implemented: …")`, so the batches of wave 2 compile alone and each replaces only its own files.
- B2 does not depend on the crate: it tests the wrapper with a fake `podman` on `PATH`.
- B6 wires the commands in `cli.rs`; it is the only batch that edits `cli.rs` and `main.rs` after B1.

## Shared contract

**Crate** `crates/kailos-lab`, binary `kailos-lab`, `publish = false`, synchronous, dependencies `serde`, `serde_json`, `toml` only (plus what B4/B6 justify and `cargo-deny` accepts). No `unwrap`/`expect` outside tests. Messages in English (development tool, exempt from Fluent).

**Errors and exit codes** (`error.rs`):

| Variant | Exit code | Meaning |
|---|---|---|
| `StepFailed { step, detail }` | 1 | a scenario step failed (`run`, `smoke`) |
| `Env(String)`, `Kvm(String)`, `Limit { name, detail }` | 125 | lab or environment error; `Kvm` says how to enable KVM, `Limit` names the limit |
| `Usage(String)` | 126 | usage error |
| `NotFound(String)` | 127 | unknown VM, snapshot or scenario |

`exec` exits with the guest command's own code.

**Report** (`report.rs`): every command returns `Report { command, ok, source: "lab" | "guest", exit_code, data: serde_json::Value, error: Option<String> }`. With `--json`, exactly one JSON object on stdout; without it, short human text. Paths of logs and screenshots are host paths under `out/lab/`.

**Configuration** (`config.rs`, file `lab/lab.toml`):
```toml
[image]
max_age_days = 7
# date = "2026-12-01"   # pinned Arch archive date (AC-16)

[limits]
max_vms = 3
memory_mb = 4096
cpus = 4
disk_gb = 15            # whole data volume: images, VM disks, snapshots, logs
```

**Paths** (`paths.rs`): data root from `KAILOS_LAB_DATA` (container default `/data`, volume `kailos-lab-data`), output root from `KAILOS_LAB_OUT` (container `/out` = host `out/lab/`), repository at `/repo` (read-only).
```
/data/lock
/data/images/base/<date>.qcow2  (+ .sha256, .sig)
/data/images/ready/<date>.qcow2
/data/vms/<name>/{disk.qcow2, vars.fd, qmp.sock, serial.log, qemu.pid, meta.json, snaps/<snap>.qcow2}
/out/<name>/{shot-<n>.png, serial.log}
```

**Subprocesses and time** (`exec.rs`): trait `Runner { fn run(&self, program: &str, args: &[String]) -> Result<Output, LabError>; }` and trait `Clock { fn now(&self) -> SystemTime; }`, real and fake implementations; every external program (`qemu-system-x86_64`, `qemu-img`, `ssh`, `scp`, `curl`, `gpgv`, `xorriso`) goes through `Runner`.

**Module interfaces** (owned by the batch in brackets):
- `qemu` [B3]: `fn args(spec: &VmSpec) -> Vec<String>`; always `-display none`, ports forwarded only on `127.0.0.1`, no `-virtfs`, no shared folder.
- `qmp` [B3]: `Qmp::connect(&Path) -> Result<Qmp>`, `screendump(&Path)`, `send_keys(&[String])`, `quit()`, `status() -> Result<String>`.
- `image` [B4]: `fn ensure_ready(cfg, runner, clock) -> Result<PathBuf>`, `fn verify_base(path, runner) -> Result<()>` (deletes on failure), `fn list() -> Result<Vec<ImageInfo>>`; `seed` [B4]: `fn cidata(dir, ssh_pubkey) -> Result<PathBuf>`.
- `kvm` [B5]: `fn check() -> Result<()>` (first call of every command that creates something); `limits` [B5]: `fn check(cfg, request) -> Result<()>` under `/data/lock`; `vm` [B5]: `create`, `start`, `stop`, `rm`, `list`, `VmSpec`; `snap` [B5]: `save`, `restore`, `list` (disk overlays, VM stopped).
- `guest` [B6]: `fn exec(vm, argv) -> Result<GuestOutput { stdout, stderr, code }>`, `fn push(vm, src, dest)`; `scenario` [B6]: TOML steps `exec`, `wait`, `push`, `key`, `shot`, `reboot`, `snap`, each with `name` and `timeout`; `cli` [B6]: commands of the plan.

**Wrapper** (`tools/lab/run.sh`) [B2]: finds the repository from its own path, checks `/dev/kvm` before creating anything, starts or reuses the container `kailos-lab` (image `localhost/kailos-lab`, built `FROM localhost/kailos-dev`), `--device /dev/kvm`, `--memory`/`--cpus` from the limits, volume `kailos-lab-data:/data`, repository `:ro` at `/repo`, `out/lab/` at `/out`, no published port; runs `kailos-lab "$@"` with `podman exec`. `just lab …`, `just lab-test`, `just lab-image`, `just lab-reset`.

## Final checklist
- [ ] Every criterion verified by its command (`/verify`)
- [ ] `just ci-local` passes
- [ ] `just spec-check` passes, traceability matrix regenerated
- [ ] Fresh-context review done (`/review`), findings fixed
- [ ] Docs, changelog and affected `docs/architecture/` diagrams updated
- [ ] Spec status set to `implemented` after merge
