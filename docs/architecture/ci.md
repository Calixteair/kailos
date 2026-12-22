# CI and publication

Four stages, from the developer's machine to a signed release.

```mermaid
flowchart LR
  subgraph E1["1. Local (before push)"]
    PC["pre-commit: fmt, clippy, shellcheck; pre-push: forbidden strings; just ci-local: all stage 2 checks (VM install planned)"]
  end
  subgraph E2["2. GitHub Actions (every PR, forks included, no secret)"]
    T["fmt, clippy, tests, bats, shellcheck, secret scan, link check"]
    VM["Full install in a VM (KVM)"]
    SEC["cargo-deny, cargo-audit, CodeQL"]
  end
  subgraph E3["3. Self-hosted runner operated by the maintainer"]
    SN["Code and dependency scanning"]
    AI["AI review: comments only, size-limited diff, on maintainer request"]
  end
  subgraph E4["4. Release (tag set by the maintainer)"]
    B["Reproducible package build"] --> SIG["GPG signature of packages and repository database"] --> PUB["Pacman repository on GitHub Releases + changelog"]
  end
  PC -->|"push / PR"| E2
  E2 -->|"maintainer label or comment"| E3
  E3 -->|"checks + comment"| E2
  E2 -->|"merge to main + tag"| E4
  PUB --> DOC["Generated documentation site (planned)"]
```

## Stage rules
- Stage 1: `just ci-local` runs the checks of stage 2 locally; the VM install through `kailos-lab` (a machine with KVM) joins it in a later lot.
- Stage 2: runs untrusted PR code, so only on disposable runners without secrets.
- Stage 3: isolated from anything else on the host, triggered by the maintainer only (author verified). The AI review only comments: it never executes code and never merges. Results come back as GitHub checks.
- Stage 3 has no KVM: no VM test runs there.
- Distribution: a **signed pacman repository** (`[kailos]`, `[kailos-testing]`) hosted on GitHub Releases. The signing key is usable only by stage 4, triggered by the maintainer.

## Documentation site (planned)
Documentation is generated from the repository by CI and published as a static site. An assistant answering questions from the docs is under consideration; it is not part of the core.
