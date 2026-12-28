---
spec: SPEC-0007
status: approved        # draft | approved (gate 2, maintainer only)
updated: 2026-12-28
---

# Plan — SPEC-0007

## Design

### Upstream facts checked on 2026-12-28 (C-4)
- crates.io: `fluent-bundle` 0.16.0 (Apache-2.0 OR MIT), `fluent-syntax` 0.12.0 (same), `unic-langid` 0.9.6 (MIT OR Apache-2.0); transitive `intl-memoizer`, `rustc-hash` (Apache-2.0 OR MIT), `tinystr` (Unicode-3.0), `self_cell` (Apache-2.0 OR GPL-2.0-only: `cargo-deny` takes the Apache-2.0 branch). All fit `deny.toml`; `just deny` stays the judge once the lockfile exists.
- `fluent-bundle` source: `FluentBundle::new` sets `use_isolating: true`, and `set_use_isolating(false)` turns the U+2068/U+2069 marks off. AC-3 requires the call; a test asserts the output.
- `fluent-langneg` is **not** used: AC-2 is "starts with `fr`, else English", so negotiation would be dead weight.
- Hyprland facts for SPEC-0011 are in its plan.
- Merge order for all lot-3 work: 0007 → 0011 → 0008 → 0009 → (0010 + 0012 in one batch). This plan merges first and creates `lib.rs`, `privilege.rs`, the `main.rs` dispatch and the exit-code table below.

### Layout and package
- Sources: `locale/en/*.ftl` and `locale/fr/*.ftl` at the repository root, one file per area, **id prefix = file stem**: `cli.ftl` (`cli-`), `link.ftl` (`link-`), `install.ftl` (`install-`), `live.ftl` (`live-`). A module later ships its own `locale/` with its own prefix (SPEC-0007 out of scope).
- `packaging/kailos/PKGBUILD` installs them to `/usr/share/kailos/locale/<lang>/` (AC-1). Lookup order for the directory: `$XDG_DATA_HOME/kailos/locale` (default `~/.local/share`) when it holds `en/`, then `/usr/share/kailos/locale`. The XDG candidate is skipped when the effective uid is 0 (C-27); `privilege::is_root()` (`rustix::process::geteuid`, safe, no `unsafe`) is the one helper, reused by `kailos link`.
- The crate becomes lib + bin: `src/lib.rs` exports `i18n` and `privilege`; `main.rs` dispatches `--version` and `msg`. Tests reach the logic without being root.

### Language selection (AC-2)
First non-empty value of: `KAILOS_LANG`, the first line of `/etc/kailos/lang`, `LC_ALL`, `LC_MESSAGES`, `LANG`. Result `fr` when the value, lowercased, starts with `fr` (`fr`, `fr_FR.UTF-8`, `fr-CA`), else `en` (`C`, `POSIX`, anything else). Empty variables are ignored. The environment and the file are read once into a `LangSources` struct passed to `select()`, so unit tests inject them. The installer's first screen exports `KAILOS_LANG` for its process, and its `system-language` step (SPEC-0010) writes `/etc/kailos/lang` (root, system-wide); the user's own `kailos.toml` is never written (C-13). A Rust reader of `kailos.toml` is added later by SPEC-0010 in `config.rs`; it may then slot in after the file.

### `kailos msg` (AC-3 to AC-5)
`kailos msg <id> [-a name=value]... [--lang xx]`. Values in canonical integer form (`0` or `-?[1-9][0-9]*`, at most 2^53 in absolute value) are Fluent numbers (plural selectors), others strings; a value holding a control or format character (`Cc`, `Cf`, newline included) is a usage error. `--lang` (and `--export <lang>`) go through the same selection rule as AC-2 (`fr*` → `fr`, else `en`) and are never used as a path component. Prints the text and one newline on stdout, with `use_isolating(false)`; `.ftl` sources may not contain bidi or other format characters (`Cf`), checked by the parity test, so the output has none. Only message ids, no attributes or terms. Exit codes come from the table below: `0` found (also after English fallback: AC-4); `2` usage; `4` id defined in no language: the id itself on stdout (never empty, AC-5), a one-line reason on stderr; `5` locale directory or `.ftl` file unreadable or invalid: id on stdout too. The id must match `[A-Za-z][A-Za-z0-9_-]*` and every argument must be valid UTF-8, else usage error `2`; a rendered text holding a control or format character (newline excepted) prints the id and exits `5`; `.ftl` files are read only when regular, and one over 1 MiB is refused (`5`). Any resolver error (unknown function, message or term) is a warning on stderr, exit `0`, like a missing argument. Stderr diagnostics have their control and format characters replaced. A missing argument is not an error: the text is printed with `{$name}` left in place and a warning goes to stderr, exit `0`. Rust code calls `i18n::msg("literal-id", &args)`; Bash calls `kailos msg` through a wrapper `kmsg` (SPEC-0010 defines it), the launcher through its generated `lmsg` (SPEC-0009).

### Exit codes of every `kailos` subcommand (one table, SPEC-0011 reuses it)
| Code | Meaning |
|---|---|
| 0 | success (skips and fallbacks included) |
| 1 | runtime error (I/O, invalid declaration; the file is named) |
| 2 | usage error |
| 3 | refused: running as root where forbidden |
| 4 | not found: `msg` id defined in no language |
| 5 | locale directory or `.ftl` unreadable or invalid |
| 6 | operation refused by a safety rule (`link --adopt`) |

### CI checks (AC-1, AC-6, AC-7), all in `cargo test` and so in `just ci-local`
- `crates/kailos/tests/i18n_catalog.rs`: parses every `.ftl` with `fluent-syntax`; fails naming each id missing on one side, each id whose variable set differs (placeables, selectors, term arguments), duplicate ids, a prefix that is not the file stem, and `Cf` characters.
- `crates/kailos/tests/i18n_usage.rs`: scans `crates/kailos*/src`, `installer/`, `core/`, `modules/` (absent directories are skipped). Accepted call forms: Rust `msg("id"`; Bash `kailos msg id`, `kmsg id`, `lmsg id`. A first argument that is not a literal id (contains `$`, a backtick or `{`) fails as "dynamic id", **except** inside a Bash function listed in `tests/i18n/dynamic-wrappers.txt` (`path:function` per line, e.g. the gum screen helper of SPEC-0010): there `kmsg "$var"` is allowed, because its ids come from data files, which are scanned too. An id absent from `locale/en/` fails by name. Comment lines are ignored.
- **Data-file ids.** Files under `installer/**/*.q` (questions, SPEC-0010) and `installer/**/*.tbl` (check tables of the installer and launcher) use `key = value` lines (answers-file syntax). The values of the keys `title`, `help`, `label`, `message`, `error` are message ids, always literal, with a known prefix, and are collected and checked exactly like code ids. SPEC-0009 and SPEC-0010 must follow this format; any other key never holds an id.
- Launcher sync: `kailos msg --export <lang>` (hidden, development) prints `id<TAB>raw pattern` for the `live-` messages only. `installer/live/messages.{en,fr}.tsv` are separate **committed** files that SPEC-0009's generator writes from it; `i18n_usage.rs` regenerates both in memory and fails when they differ from the committed files (AC-1). `live.ftl` may use neither selectors nor terms (the launcher only substitutes `{$name}`); `i18n_catalog.rs` enforces it. Skipped only while `installer/live/` does not exist; SPEC-0009's tasks must not merge without it.

## Files touched
| Path | Change | Notes |
|---|---|---|
| `locale/{en,fr}/cli.ftl` | new | usage, `msg` errors |
| `crates/kailos/src/{lib.rs,privilege.rs}` | new | lib/bin split, root check |
| `crates/kailos/src/i18n/{mod,lang,catalog,export,run}.rs` | new | selection, bundles, fallback, `--export`, the `kailos msg` runner (tested in process) |
| `crates/kailos/src/main.rs` | edit | dispatch, usage through Fluent |
| `crates/kailos/Cargo.toml`, `Cargo.lock` | edit | `fluent-bundle`, `fluent-syntax`, `unic-langid`, `rustix` |
| `crates/kailos/tests/{version.rs,msg.rs,i18n_catalog.rs,i18n_usage.rs,json_invariance.rs,common/mod.rs}`, `tests/i18n/dynamic-wrappers.txt` | edit, new | `version.rs` synopsis now translated; tests adapt to the uid (PKGBUILD runs them as `builder`) |
| `packaging/kailos/PKGBUILD`, `packaging/tests/kailos-msg.bats` | edit, new | install `locale/`, test inside the package container |
| `docs/architecture/{overview,kailosd}.md`, `CHANGELOG.md` | edit | `kailos i18n` becomes `kailos msg` |

## Decisions to record
- ADR-0089 "Language setting and `kailos msg`": order `KAILOS_LANG`, `/etc/kailos/lang`, locale variables; Bash reads Fluent only through the binary; `kailos i18n` in `kailosd.md` renamed `kailos msg`; the shared exit-code table.

## Risks
| Risk | Mitigation |
|---|---|
| One process per message makes a Bash screen slow | about 1 ms each; accepted for the installer's few screens; a batch mode is a later addition if measurement shows a need; measured with `kailos bench` before any claim (C-39) |
| Scanner misses a dynamic id in unusual Bash | forbids `$`/backticks in the id position; shellcheck stays on; review rule in `installer/README.md` |
| `fluent-bundle` releases slowly (last May 2025) | pinned by `Cargo.lock`; `.ftl` is a standard format, parser swap is local to `catalog.rs` |
| `self_cell` dual licence flagged by deny | allowed through its Apache-2.0 branch; verified by `just deny` |
| Tests assume root, but the package build runs `cargo test` as `builder` | no test needs root: root behaviour is proved by an injected identity (unit) and by a bats test in the package container |
| Root writes `/etc/kailos/lang` wrongly | the file is validated by the same rule; any value other than `fr*` means English |

## Verification
| Criterion | Kind | Verification |
|---|---|---|
| AC-1 | bats + test | `packaging/tests/kailos-msg.bats` — "locale files are installed under /usr/share/kailos/locale for en and fr"; `crates/kailos/tests/i18n_usage.rs::launcher_messages_equal_the_ftl_files` |
| AC-2 | unit + bats | `crates/kailos/src/i18n/lang.rs::tests::{kailos_lang_wins, etc_file_before_locale, lc_all_before_lang, fr_prefix_only, empty_ignored, lang_flag_never_a_path}`; `src/i18n/catalog.rs::tests::{xdg_dir_used_when_not_root, xdg_dir_ignored_when_root}` (injected identity); `packaging/tests/kailos-msg.bats` — "the XDG locale override is ignored as root" (container root); `msg.rs::binary_xdg_override_matches_uid` adapts to the uid |
| AC-3 | integration | `crates/kailos/tests/msg.rs::{named_arguments_are_substituted_without_bidi_marks, control_characters_in_values_are_refused}` (bytes checked against U+2066 to U+2069, U+200E/F, U+061C) |
| AC-4 | integration | `crates/kailos/tests/msg.rs::missing_french_message_falls_back_to_english_exit_0` (fixture locale dir) |
| AC-5 | integration | `crates/kailos/tests/msg.rs::id_missing_everywhere_prints_the_id_and_exits_4` |
| AC-6 | test | `crates/kailos/tests/i18n_catalog.rs::{same_ids_in_both_languages, same_variables_per_id}` (assertion text names ids; a negative fixture test proves it fails) |
| AC-7 | test | `crates/kailos/tests/i18n_usage.rs::{every_literal_id_is_defined, no_dynamic_ids_outside_listed_wrappers, data_file_ids_are_defined}` plus the same against a negative fixture tree |
| AC-8 | integration | `crates/kailos/tests/json_invariance.rs::json_stdout_is_identical_in_en_and_fr` (`KAILOS_LANG=en` vs `fr`), checked on `kailos link --json` once SPEC-0011 lands (the next merge); until then the stand-in `msg_has_no_json_mode` asserts `kailos msg x --json` exits 2 |

## Choices to confirm at gate 2
| # | Choice | Recommended | Alternative |
|---|---|---|---|
| Q-A | Persistent language setting | `/etc/kailos/lang` (system, root-written by the installer) plus `KAILOS_LANG` | a `language` key in the user's `kailos.toml` once its schema exists (user-owned, per user) |
| Q-B | Bash access to messages | one process per call through `kailos msg` (`--export` serves the launcher only) | a generated Bash associative array per screen |
| Q-C | Launcher check | committed `messages.{en,fr}.tsv` compared in `cargo test` | regenerate at package build only, check in the PKGBUILD |
| Q-D | Crates | `fluent-bundle` + `fluent-syntax` + `unic-langid`, no `fluent-langneg` | add `fluent-langneg` for future languages |
