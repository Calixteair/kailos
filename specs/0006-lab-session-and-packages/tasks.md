---
spec: SPEC-0006
updated: 2026-12-27
---

# Tasks — SPEC-0006

<!-- Batches with disjoint files: one agent per batch, batches of a wave run
in parallel. Every batch names the command that proves it is done. -->

`cargo` commands run in the check image: `tools/dev/run.sh cargo …`. Batches marked KVM need a machine with `/dev/kvm`.

| Batch | Wave | Files owned | Criteria | Verification | Status |
|---|---|---|---|---|---|
| B1 | 1 | `crates/kailos-lab/src/{scenario,image_check,guest,qemu,vm,lab,cli,lib}.rs`, `crates/kailos-lab/src/vm/**`, `crates/kailos-lab/tests/{scenario,json}.rs`, `crates/kailos-lab/Cargo.toml`, `Cargo.lock`, `deny.toml` (only if `png` needs it) | AC-3 (`report`), AC-4, SPEC-0005 AC-8 (fallback cases) | `tools/dev/run.sh cargo clippy -p kailos-lab --all-targets -- -D warnings && tools/dev/run.sh cargo test -p kailos-lab && tools/dev/run.sh cargo deny check` | done |
| B2 | 1 | `crates/kailos-lab/src/{seed,image,paths,prune}.rs`, `crates/kailos-lab/tests/image.rs` | AC-5 (VM marker) | `tools/dev/run.sh cargo test -p kailos-lab --test image && tools/dev/run.sh cargo test -p kailos-lab -- seed image paths prune` | done |
| B3 | 1 | `tools/pkg/test.sh`, `packaging/tests/helper.bash`, `packaging/tests/host-guard.bats`, `tests/lab/package-lane.bats`, `justfile` | AC-6, AC-5 (lane choice) | `tools/dev/run.sh bats tests/lab/ && just package-test --lane container` | done |
| B4 | 2 | `lab/scenarios/{hyprland,packages}.toml`, `lab/fixtures/hyprland.lua`, `lab/tests/{hyprland,packages}.bats`, `lab/tests/helper.bash` | AC-1, AC-2, AC-3, AC-5 | `just lab-test` (KVM), `just package-test` (KVM) | done |
| B5 | 3 | `docs/architecture/lab.md`, `lab/README.md`, `CHANGELOG.md`, `docs/traceability.md`, `specs/0005-kailos-lab/plan.md`, `specs/0006-lab-session-and-packages/*` | all (verification run) | `just ci-local && just lab-test && just package-test` (KVM) | done |

Status: `todo` → `doing` → `done` (verified) or `blocked` (say why below).

- B1, B2 and B3 touch disjoint files and run in parallel. B3 tests the VM lane with a fake `tools/lab/run.sh`; it depends only on the scenario name `packages` and the `report` keys below.
- B4 needs B1 and B2 merged into the branch: it tunes the scenarios on a real VM (package names, timeouts, the Lua configuration).
- SPEC-0005 AC-8 already reads "first failed step that has no fallback"; B5 updates its plan verification row to name the fallback tests of B1.

## Shared contract

**Scenario format** (`scenario.rs`, extends SPEC-0005):

```toml
[vm]
display = true            # new, default true; false: no display device (`-vga none`)

[[step]]
name = "hyprland on the virtual display"
wait = ["hyprctl", "-j", "monitors"]
timeout = 120
report = { key = "output", value = "virtual-display" }   # set when the step succeeds
else = [                                                 # run when this step fails
  { name = "start headless", exec = ["…"], timeout = 60 },
  { name = "headless shot", exec = ["grim", "/tmp/headless.png"], timeout = 30,
    report = { key = "output", value = "headless" } },
  { name = "fetch shot", pull = { src = "/tmp/headless.png", label = "headless" },
    timeout = 30, check = "not_uniform" },
]

[[step]]
name = "package tests"
exec = ["sudo", "…"]
report = { key = "tests", stdout = "last_line" }         # trimmed last non-empty stdout line
```

- `else`: a list of steps, one level only (a fallback step has no `else`). When the step fails, its fallback steps run in order and the scenario goes on; if a fallback step fails, the scenario stops there, naming that fallback step. A step that failed and was recovered is listed with `"recovered": true`.
- `report`: `{ key, value }` or `{ key, stdout = "last_line" }` (exec and wait steps only). Later steps overwrite a key. A key set only by a step that failed is not reported.
- `pull = { src, label }`: copy a guest file to `out/<vm>/<label>.png` (host path in the result), through `scp` with the lab key, bounded by the step timeout.
- `check = "not_uniform"`: on `shot` and `pull` steps; the step fails with `screenshot is a single uniform colour (#rrggbb)` when every pixel of the PNG is equal (`image_check::not_uniform(path) -> Result<()>`, `png` crate).
- `push` copies directories too (`scp -r`).
- `kailos-lab run <scenario> [--keep] [--no-display]`: `--no-display` forces `[vm] display = false`.

**Result**: `run` and `smoke` add `data.report` (object of string values, `{}` when empty) and `data.steps[].recovered` (bool). Human text ends with one `key: value` line per reported key, sorted by key.

**VM marker** (`seed.rs`, `image.rs`): the ready image provisioning writes `/etc/kailos-lab-vm` (content `kailos-lab`, mode 0644, root-owned). `seed::VERSION: u32` (3 at the end of this spec, 2 in the first draft of this contract); the ready image is named `ready/<date>-v<VERSION>.qcow2` (a side file `.seed` in the first implementation; replaced after review because a rebuild overwrote an image still backing a VM). An image of another version is never reused nor overwritten; it is pruned by the rules of SPEC-0005 once unused.

**Package guard** (`packaging/tests/helper.bash`): runs when `KAILOS_PKG_TEST=1` AND (`/run/.containerenv` exists OR (`/etc/kailos-lab-vm` exists AND `systemd-detect-virt --vm` succeeds)). The refusal message stays `refusing to run outside the package test container or VM (use: just package-test)`.

**Lanes** (`tools/pkg/test.sh`): `test.sh [--lane vm|container] [--repo-setup]`.
- Both lanes run `tools/pkg/build.sh` (through `tools/dev/run.sh`) when `out/repo/kailos.db` is missing or older than the newest file under `packaging/`.
- Default: `vm` when `/dev/kvm` is readable and writable, else prints `package-test: KVM not usable, running in a container` and uses `container`.
- `vm`: `tools/lab/run.sh run packages`; prints the `tests` report as `package-test: <n> tests passed in a VM`, exit code of the wrapper. `--repo-setup` stays container only.
- `container`: unchanged from SPEC-0003.
- `just package-test *ARGS` passes its arguments to `test.sh`.

**Packages scenario** (`lab/scenarios/packages.toml`): pushes `out/repo` to `/repo`, `packaging` to `/packaging`, `installer` to `/installer`, `tools/pkg` to `/tools-pkg` (same paths as the container), installs `bats bats-assert bats-support`, runs `sudo env KAILOS_PKG_TEST=1 bats --print-output-on-failure /packaging/tests` and reports `tests` as the number of passed tests.

## Final checklist
- [x] Every criterion verified by its command (`/verify`)
- [x] `just ci-local` passes
- [x] `just spec-check` passes, traceability matrix regenerated
- [x] Fresh-context review done (`/review`), findings fixed
- [x] Docs, changelog and affected `docs/architecture/` diagrams updated
- [ ] Spec status set to `implemented` after merge
