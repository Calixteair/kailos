@AGENTS.md

# Claude Code specifics

- Private context (maintainer only, not in git) is loaded from `CLAUDE.local.md` when present.
- Large or multi-file tasks: plan first, then split into work items with disjoint files (one subagent per item).
- Before presenting a large block of new code: run `/simplify`; on new first-party code: run the Snyk code scan and fix findings.
- UI or visual work (installer screens, Quickshell shell, native apps, site): use the design skills before writing UI code.
- This repository will also be a Claude Code plugin marketplace (planned): plugins will live under `plugins/` and follow the official plugin structure.
- Commit trailer: `Co-Authored-By: Claude <model> <noreply@anthropic.com>`.
