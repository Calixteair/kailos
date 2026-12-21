---
id: SPEC-NNNN
title: Short imperative title
status: draft        # draft | clarified | approved | planned | implemented | superseded
tier: T2             # T2 = feature or module (T0/T1 do not use this template)
author: <github-handle>
created: YYYY-MM-DD
updated: YYYY-MM-DD
adrs: []             # e.g. [ADR-0003]
supersedes: null     # SPEC-NNNN or null
superseded_by: null
---

# SPEC-NNNN — Title

<!--
One page maximum. If it grows beyond that, or touches more than ~8-10 files,
split it into several specs. This file says WHAT and WHY, never HOW
(the how goes in plan.md, after gate 1).
-->

## Problem
What is wrong or missing today, in two to four sentences. Link the issue if any.

## For whom
Who benefits (end user, module author, maintainer, CI) and in which situation.

## Scope
- In: …
- In: …

## Out of scope
- … (say where it goes instead: later spec, module, phase)

## Acceptance criteria
<!--
EARS wording, numbered, one behaviour per criterion. Each criterion must be
checkable by a command (test, kailos-lab scenario, kailos bench, headless
capture); its verification is named in plan.md. Patterns:
  Ubiquitous : THE <component> SHALL <response>.
  Event      : WHEN <trigger>, THE <component> SHALL <response>.
  State      : WHILE <state>, THE <component> SHALL <response>.
  Unwanted   : IF <condition>, THEN THE <component> SHALL <response>.
  Optional   : WHERE <feature is present>, THE <component> SHALL <response>.
Tests cite their criterion: `// verifies: SPEC-NNNN/AC-n` (Rust) or
`# verifies: SPEC-NNNN/AC-n` (bats, shell).
-->
- **AC-1** — WHEN …, THE … SHALL …
- **AC-2** — IF …, THEN THE … SHALL …

## Open questions
<!-- Filled by /clarify. Every question is answered (or the spec is cut)
before status moves to `clarified`. Never guess an answer. -->
| # | Question | Answer |
|---|---|---|
| Q1 | … | |

## References
- Decisions: …
- Related specs: …
