---
spec: SPEC-0011
status: approved        # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

# Plan — SPEC-0011

## Design

### Upstream facts checked on 2026-12-28 (C-4)
- Hyprland 0.57 wiki (Configuring > Core, "Using multiple configuration files"): `require` accepts an absolute path, a path relative to `hyprland.lua`, or a system module name; for a module that does not exist, `require` **throws in the calling file and stops the main config**; `pcall(require, "x")` catches it. So Hyprland's tolerant include is `pcall(require, "/abs/path")`, one line per source, with `missing_ok = true`. `dofile` is not documented there: not used.
- Not verified here: whether other applications tolerate a missing include (tmux `source-file -q`, git `[include]`, kitty `include` are from memory). Lot 4 must verify each against upstream docs when it writes the declaration; until then the safe default is `missing_ok = false`, which means generated merge.
- Crates (crates.io, 2026-12-28): `toml` 1.2.3, `serde_json` 1.0.157, `sha2` 0.11.3, `rustix` 1.1.7, all MIT OR Apache-2.0 (rustix also with LLVM exception); `toml`, `serde`, `serde_json` already in `Cargo.lock` through `kailos-lab`.

Merge order for all lot-3 work: 0007 → 0011 → 0008 → 0009 → (0010 + 0012 in one batch). This plan owns adding `toml` (and `serde`, `serde_json`, `sha2`) to `crates/kailos/Cargo.toml`; SPEC-0010 later adds a `kailos.toml` reader in `crates/kailos/src/config.rs` on top of it. Exit codes follow the single table of SPEC-0007's plan.

### Declarations (data, no code)
`<data>/link/<app>.toml` for the core, `<data>/modules/<module>/link/<app>.toml` for modules, where `<data>` is `$XDG_DATA_HOME/kailos` if it exists, else `/usr/share/kailos` (the linker never runs as root, so the XDG override is always allowed). Core declaration:
```toml
app = "hyprland"
config_dir = "hypr"                    # under $XDG_CONFIG_HOME
entry = "hyprland.lua"                 # file the application reads
comment = "--"                         # comment prefix, for the header
include = 'pcall(require, "{path}")'   # optional template; {path} absolute
missing_ok = true                      # the include tolerates a missing file
defaults = "files/hypr/hyprland.lua"   # relative to the declaring root
override = "hypr/hyprland.lua"         # under ~/.config/kailos/user/
```
A module adds `app = "hyprland"` with `[[fragment]] path = "files/hypr/x.lua"` (optional `order`, default 50). Mode is **include** when `include` is set and `missing_ok = true`, otherwise **generate**. Fragments of active modules are ordered by `(order, module, path)`; active modules come from `$XDG_STATE_HOME/kailos/modules/active` (one name per line, absent = none; written by the module manager in P2, by fixtures now). Module names must match `^[a-z0-9][a-z0-9-]*$` (from `active` and from directory names). Validation rejects unknown keys, `..` or absolute paths in relative fields, and control characters, quotes or backslashes in any path put in a template.

### Rendering
- **Include**: header comment (generated, where to edit), then the template once for `defaults`, once per fragment, once for the override path. No file is read, so the override may not exist (AC-1).
- **Generate**: header, then each source under a `comment` banner naming it; defaults, fragments, the override only if it exists (AC-2). Content is copied verbatim, no format awareness (spec Q3). Sources are read through a bounded reader: a source resolved outside its declaring root is a declaration error.

### Ownership state (AC-4, AC-6)
`$XDG_STATE_HOME/kailos/link/state.json`: `{ "version": 1, "files": { "<abs target>": "<sha256 of what kailos wrote>" } }`, written atomically, only when it changes. For each target: absent → create; a regular file whose sha256 equals the recorded one → ours and untouched, rewrite if the rendering differs; a file with no record, a different hash or a symbolic link → **skipped**, never read further. If the state is lost, an existing file already equal to the rendering is recorded without being rewritten; any other becomes skipped, which is the safe direction. Writes go to a temporary file in the same directory and `fsync`; **creating** a file and **adopting** use `renameat2(RENAME_NOREPLACE)` (`rustix::fs::renameat_with`), so nothing that appeared meanwhile is replaced; updating a file the state proves ours uses a plain `rename`.

### Pipeline and CLI (AC-3, AC-7 to AC-11)
`kailos link [APP...] [--dry-run] [--json] [--adopt]`. Order: refuse as root (`privilege::is_root()`, shared with SPEC-0007, before anything, dry run included) → load and validate all declarations → render everything in memory → bound each target → classify → apply. Any error before apply stops the whole run with nothing written (AC-8). Bounding (AC-11): `config_dir` is resolved to its canonical path (a symbolic link to a dotfiles repository is allowed) and is refused when it equals or lies under `$XDG_CONFIG_HOME/kailos/` (this protects `kailos.toml` and `user/`); the canonical parent of the entry plus its file name must lie under it. All comparisons are by components (`Path::starts_with`), never string prefixes; otherwise the declaration is refused. The override path is never written, except by adoption, and is checked to lie under `user/`. The linker creates nothing under `kailos/user/` or `kailos.toml` on its own, tested by a tree hash.
`--adopt APP`: for a skipped target that is a regular file, with nothing at the override (`symlink_metadata` is `NotFound`), create the override's parents, `rename` the file there unchanged, then write the kailOS file and record it. A symbolic link, an existing override or a `rename` across devices is refused with its own error and exits `6`, nothing moved. `--dry-run` combines with `--adopt`.
Exit codes from the SPEC-0007 table: `0` done (skips included), `1` error (names the file), `2` usage, `3` refused as root, `6` adoption refused. `--json` prints one object `{"dry_run":bool,"written":[{"app","path","action":"created|updated"}],"kept":[…],"skipped":[{"app","path","reason":"unmanaged|modified|symlink"}],"adopted":[…]}`; on error `{"error":{"code","file"}}`. Keys are never translated (ADR-0083); human text uses `link-*` ids. Errors are one `LinkError` enum (`thiserror`-free, manual `Display`): `Io{path,op}`, `Declaration{file,reason}`, `OutOfBounds{path}`, `State{..}`, `AdoptRefused{..}`; no `unwrap`/`expect` (C-35).

### Tests: nothing real before lot 4
Fixtures in `crates/kailos/tests/fixtures/link/`: `include-app.toml` (tolerant), `generate-app.toml`, two fixture modules with fragments, and bad declarations. Every test sets `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_DATA_HOME` to a `tempfile` directory. No test assumes root: the package build runs `cargo test -p kailos` as `builder`, while `just test` runs as container root. Logic tests call `link::run(&Context, Identity)` through the library with an injected identity (user or root). Binary tests adapt to the uid (`link_cli.rs` expects exit 3 when run as uid 0 and the normal result otherwise). Root refusal by the real binary is proved by `packaging/tests/kailos-link-root.bats` in the package container (root).

## Files touched
| Path | Change | Notes |
|---|---|---|
| `crates/kailos/src/link/{mod,decl,render,state,bounds,apply,adopt,report,error}.rs` | new | one concern each, functions about 30 lines |
| `crates/kailos/src/main.rs`, `Cargo.toml`, `Cargo.lock` | edit | `link` subcommand; `serde`, `toml`, `serde_json`, `sha2`, `rustix`; dev: `tempfile` |
| `locale/{en,fr}/link.ftl` | new | `link-*` messages, parity checked by SPEC-0007 |
| `crates/kailos/tests/{link.rs,link_cli.rs}`, `tests/fixtures/link/**`, `packaging/tests/kailos-link-root.bats` | new | |
| `crates/kailos/tests/json_invariance.rs` | edit | adds the `link --json` invocations (SPEC-0007) |
| `docs/architecture/{modules,updates}.md`, `CHANGELOG.md` | edit | declaration format, state file, adoption |

## Decisions to record
- ADR-0090 "Linker declarations and ownership state": TOML declarations shipped by core and modules, `include` only with `missing_ok`, sha256 state file, no-replace writes, bounded adoption.

## Risks
| Risk | Mitigation |
|---|---|
| A malicious module declaration reads a secret into a generated file | sources bounded to their declaring root; third-party modules stay pinned and shown (C-28) |
| Race between check and rename | `RENAME_NOREPLACE` for create and adopt; target re-hashed just before an update |
| Tests run as `builder` or as root depending on the lane | no test requires either; root proved by injection plus a bats test |
| Application whose missing include is misjudged | default `missing_ok = false`; lot 4 verifies each application upstream |
| Stow-style symbolic links on `config_dir` | resolved canonically; entry symlinks are skipped |
| State file lost or edited | every doubtful file becomes skipped, never overwritten |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | integration | `crates/kailos/tests/link.rs::include_mode_orders_defaults_fragments_override_and_override_may_be_missing` |
| AC-2 | integration | `crates/kailos/tests/link.rs::generate_mode_concatenates_in_order_with_header` |
| AC-3 | integration | `crates/kailos/tests/link.rs::user_directory_and_kailos_toml_are_never_touched` (tree hash before/after every scenario) |
| AC-4 | integration | `crates/kailos/tests/link.rs::{foreign_file_is_skipped, user_modified_file_is_skipped, symlink_entry_is_skipped}` |
| AC-5 | integration | `crates/kailos/tests/link.rs::{adopt_moves_file_then_writes_kailos_file, adopt_refused_when_override_exists, adopt_refused_for_symlink, create_does_not_replace_a_file_that_appeared}` |
| AC-6 | integration | `crates/kailos/tests/link.rs::{second_run_writes_nothing, module_deactivation_updates_entry, override_change_updates_generated_file}` (inode and mtime compared) |
| AC-7 | integration | `crates/kailos/tests/link.rs::dry_run_lists_and_writes_nothing` |
| AC-8 | integration | `crates/kailos/tests/link.rs::{invalid_declaration_keeps_previous_file, unreadable_fragment_names_file_and_exit_1}`; unit `link/decl.rs::tests::rejects_unknown_keys_and_unsafe_paths` |
| AC-9 | integration | `crates/kailos/tests/link_cli.rs::json_reports_written_kept_skipped` (parsed with `serde_json`) |
| AC-10 | integration | unit `crates/kailos/src/link/mod.rs::tests::root_identity_refused_before_any_read` (injected identity); `crates/kailos/tests/link_cli.rs::exit_code_matches_uid` (3 as root, normal otherwise); `packaging/tests/kailos-link-root.bats` — "kailos link refuses as root and changes nothing" |
| AC-11 | integration | `crates/kailos/tests/link.rs::{dotdot_entry_refused, symlinked_dir_escape_refused, path_under_user_dir_refused, kailos_toml_target_refused, sibling_prefix_dir_not_confused}` |

## Choices to confirm at gate 2
| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Active modules source | `$XDG_STATE_HOME/kailos/modules/active`, one name per line | `kailos link --modules a,b` argument only, the module manager passing it |
| Q-B | Ownership record | sha256 in `link/state.json` | marker line in each generated file (breaks for include entries users may edit) |
| Q-C | Error policy | any error stops the whole run, nothing written | per-application: apply the healthy ones, exit 1 |
| Q-D | Root check helper | `privilege.rs` from SPEC-0007 (merged first) | duplicate a 3-line `geteuid` in `link/` |
| Q-E | Tolerance default | `missing_ok = false` until lot 4 verifies the application | trust the declaration author |
