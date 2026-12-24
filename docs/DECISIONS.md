# Decisions

Why sruman is the way it is. One entry per decision: dependencies above all
(ARCHITECTURE.md §10.2), but also layouts, formats and trade-offs a newcomer would
question. Newest last. When a decision is reversed, add a new entry and point the old one
to it; don't delete history.

Format:

```markdown
## <YYYY-MM-DD> <short title>

**Decision**: <what>. **Why**: <the reason, the constraint>. **Alternatives**: <what else
was considered, and why not>. **Cost**: <weight, binary size, lock-in>, if any.
```

---

## 2026-12-05 The target architecture, from the rust template

### Layers and crate rules

**Decision** (the user, through the QA selector): sruman follows the rust template's
layers (ARCHITECTURE.md §1.1): `libsruman` holds the domain and the use cases together
(one frontend shares them, so a separate use-case crate would add nothing yet). The crate
rules are [CRATES.md](../crates/README.md), checked by the template's `scripts/check_crates.py`; the
crates stay at the repository root and keep their names. **Why**: the frontends only read
input and draw, so behaviour is the same everywhere and tested without a UI; the compiler
enforces the boundaries. **Alternatives**: moving every crate into `crates/` (path churn
for CI and packaging), a use-case crate in every repository (busywork for one frontend).
**Cost**: the refactor in ARCHITECTURE.md §0.

### Fakes at ports, no mock library

**Decision**: what tests can't use for real (time, input, a terminal, a service) sits behind
a port with a hand-written fake (ARCHITECTURE.md §7.7). **Why**: mocks pin how code works
inside and break on every refactor; fakes are asserted on results.

### Questions through the QA selector, up front

**Decision** (the user): agents ask every open question before a job, in the question
selector, each option with its pros and cons, the recommended one first (AGENTS.md rule
9); a point enters the docs only once agreed there (rule 12). **Why**: the user decides
what matters once, with the trade-offs in view, instead of finding a guess in the code.

### Dependabot: one grouped pull request

**Decision** (the user): dependabot groups every Cargo update, majors included, into one
weekly pull request, and every GitHub Actions update into another. **Why**: one pull
request a week to review, and the lockfile moves as a whole. **Alternatives**: majors in
pull requests of their own (more pull requests). **Cost**: a major that breaks the build
holds the whole group until it's fixed in that pull request.

## 2026-12-06 The process tests keep the real clock

**Decision**: the tests of `process::stop`, `diag::run_tool`, the fetch stall timeout and
the supervisor run real processes and sockets on the real clock; their only time
assertions are upper bounds 10 times or more above the timeout they check (300 ms against
3 to 5 s). **Why**: what they test is that a real child or a real connection is stopped in
time; a fake clock can't make a real process exit. Everything else that needs time, input
or a service already has its port (ARCHITECTURE.md §7.7). **Alternatives**: a `Clock`
port in the polling loops (the tests would still wait for real processes). **Cost**: a
machine slowed tenfold could fail them.

## 2026-12-06 The command line's definitions are exempt from `missing_docs`

**Decision**: `sruman::cli` allows `missing_docs`; every other public item is documented.
**Why**: clap prints a definition's doc comment in `--help`, so documenting the
positional arguments and values that have no help text today would change what sruman
prints; the refactor changes nothing a user sees. **Alternatives**: documenting them
(changes `--help` and the help snapshots). **Cost**: a new argument without a doc comment
isn't flagged; the help snapshots still show it.

## 2026-12-07 Version 0.2.0 after the architecture refactor's audit

**Decision**: the audit ends with the version bump docs/agents/AUDIT.md §7 asks for: 0.1.0,
the last release, to 0.2.0. No tag and no release: that waits for the owner.
**Why**: the unreleased changes break libsruman's API for code that matches or builds its
types: `KeptBecause` has a new variant (`Steam`) and `CleanPolicy` a new field. Before 1.0,
a breaking change bumps the minor version.

## 2026-12-07 Keep rustls on aws-lc-rs (ureq 3.6's default)

(The client is `reqwest` since 2026-12-22, on the same provider: see "`reqwest` for HTTP"
below.)

**Decision**: keep `ureq`'s default `rustls` crypto provider (`aws-lc-rs`) instead of
wiring `ring` manually. **Why**: `ureq 3.6` switched its `rustls` feature from `ring` to
`aws-lc-rs` and removed the `_ring` feature; `aws-lc-rs` is actively maintained and is the
ecosystem default for `rustls`, whereas `ring`'s last release (`0.17.14`, March 2025) is
over a year old (AGENTS.md rule 7). `ring` still compiles C/assembly and is not compiled
or linked in this workspace (its lockfile entry is only an inactive weak optional
dependency of `rustls-webpki`). **Alternatives**: depend on `ureq` with
`rustls-no-provider`, add `rustls` directly with `ring`, and install the provider manually
(extra wiring, aging crypto crate, and dual-provider risk for downstream `libsruman`
users). **Cost**: `aws-lc-sys` needs `cmake` and a C compiler at build time.

## 2026-12-21 Quick gate per commit, all gates before a push

**Decision**: every commit passes `scripts/gates.sh quick` (formatting, clippy and tests at
the default level); the full `scripts/gates.sh` runs once, before a push and before an
agent reports a job done (AGENTS.md rule 1, ARCHITECTURE.md §11). **Why**: the full run
builds clippy and the tests three times, too slow for small commits; the quick gate still
keeps each commit building and passing its tests, so commits can be cherry-picked and
bisected. **Alternatives**: the full gates on every commit (slow, and it pushes towards
bigger commits); only `cargo check` and fmt per commit (a commit with a failing test can
land). **Cost**: a failure at another feature level, in the docs or in `cargo deny` shows
up at the end of a job instead of at the commit that caused it.

## 2026-12-21 `cargo update` at the start of every job

**Decision**: every job starts with `cargo update`; a changed `Cargo.lock` passes the quick
gate and is committed on its own, `chore: bump deps`, before any other change (AGENTS.md
rule 7, WORKFLOW.md phase 0). **Why**: the work is built and tested against current
dependencies, and the bump can be cherry-picked or reverted apart from the work.
**Alternatives**: updating once before a push (the work was tested against stale
dependencies; a break shows up late); folding the lock into the first change (unrelated
churn in that commit). **Cost**: one more commit in most jobs.

## 2026-12-21 Manual upgrades weighed, never silent

**Decision**: after `cargo update`, agents check what it could not apply (new majors) and
new APIs of updated crates; each that would improve the project goes to the user in the QA
selector with its pros, cons and price, and is done only if picked (AGENTS.md rule 7,
WORKFLOW.md phase 0). **Why**: a major upgrade can remove code or speed things up, but it
can also break an interface or raise the MSRV; the user decides with the trade-off in
front of them. **Alternatives**: waiting for dependabot's weekly pull request (no
assessment of what the upgrade buys); upgrading majors without asking (surprise breakage).
**Cost**: one more question in jobs where an upgrade is worth it.

## 2026-12-21 Smallest commits, one changelog commit per job

**Decision**: each commit is the smallest change that stands on its own (builds, passes the
quick gate, carries its tests and the docs it makes true); CHANGELOG lines are written
together in one `docs: update changelog` commit before a push (AGENTS.md rule 2,
WORKFLOW.md § Commits). **Why**: small commits can be cherry-picked onto other branches and
reverted alone; a CHANGELOG line in each commit makes nearly every cherry-pick conflict on
`CHANGELOG.md`. **Alternatives**: the changelog line in each commit (complete commits, but
conflicting cherry-picks); tests, code and docs in separate commits (a fix could be picked
without its regression test, and a test-only commit fails on its own). **Cost**: a
cherry-picked change needs its changelog line picked or written by hand.

## 2026-12-21 The user picks the branch

**Decision**: agents always ask, in the QA selector, which branch a change goes into (a new
branch, the current one, or another), even when nothing else is open (AGENTS.md rule 9).
**Why**: where a change lands (a pull request, a release branch, straight onto the default
branch) is the user's decision, and a wrong guess means moving commits around.
**Alternatives**: always a new `feat/`/`fix/` branch (wrong when the user works on one
branch, or wants the change on an existing one). **Cost**: one question in every job.

## 2026-12-21 Skills in `.agents/skills`, linked for Claude Code

**Decision**: the skills live in `.agents/skills/`, which Codex and Antigravity read; the
symbolic link `.claude/skills` points there for Claude Code, which reads only
`.claude/skills/`. **Why**: one copy of each skill for every agent; the vendor-neutral path
is read by two of the three without help. **Alternatives**: a copy per agent (they drift
apart); `.claude/skills` as the real directory and `.agents/skills` as the link (the same,
with the link on the side of the agents that read the shared path). **Cost**: a Windows
clone without symbolic links enabled (`core.symlinks`) gets a text file instead of the
link, and Claude Code finds no skills there.

## 2026-12-21 One `AGENTS.md` for every coding agent

**Decision**: `AGENTS.md` holds the instructions for every agent, with a table of what
each one reads, where its skills are and which tool is its QA selector (Claude Code
`AskUserQuestion`, Codex `request_user_input`, Antigravity `ask_question`), and how to
ask without one. `CLAUDE.md` only imports it (`@AGENTS.md`), because Claude Code reads
`AGENTS.md` itself only when there is no `CLAUDE.md`. **Why**: Codex, Antigravity and most
other agents read `AGENTS.md`; one file means no two agents follow different rules
(AGENTS.md rule 12). Procedures stay in `docs/agents/` and the skills, so `AGENTS.md`
stays short, well under Codex's 32 KiB and Antigravity's 24 KB per-file limits.
**Alternatives**: a file per agent (`CLAUDE.md`, `GEMINI.md`, ...) with copied rules
(they drift apart); a symbolic link `CLAUDE.md` → `AGENTS.md` (no place for lines only
Claude Code needs, and Claude Code's editing tools refuse to write through it).

## 2026-12-21 Crates in `crates/`

**Decision**: the crates sit in `crates/`, each in the folder of its name, as in the
template; they were at the repository root. **Why**: the user asked for it: the root keeps
the workspace, docs and scripts apart from the crates, and the layout matches the
template's other projects. **Alternatives**: the crates at the root (the old layout).

## 2026-12-21 `libsruman` is `sruman-core`

**Decision**: the domain crate is `sruman-core` (folder `crates/sruman-core`, Rust path
`sruman_core`), the template's name for it, instead of `libsruman`. **Why**: the user
chose the template's names for this project. crates.io keeps `libsruman` at its last
version; `sruman-core` is a new name there. **Alternatives**: keep `libsruman` (no rename
for dependents, but unlike the template).

## 2026-12-21 crates.io publishing off for now

**Decision**: `deploy.yml`'s crates.io job is commented out; a tag makes the GitHub
release only. **Why**: the user stopped crates.io publishing until they decide what
happens there to the renamed crates. **Alternatives**: keep publishing (it would publish
the new names before that decision).

## 2026-12-21 The crate rules in `crates/README.md`

**Decision**: the crate rules (the graph, what each crate may depend on, who owns what)
moved from `docs/CRATES.md` to `crates/README.md`, where the template keeps them.
**Why**: the user asked for a README at the `crates/` level, as in the way* projects; the
rules are what that README says, so one file holds them. **Alternatives**: keep
`docs/CRATES.md` and add a short `crates/README.md` pointing to it (two files to keep in
step).

## 2026-12-22 `reqwest` for HTTP

**Decision** (the user, through the QA selector): the default `Fetch` is `ReqwestFetch`, on
`reqwest`'s blocking client with rustls (`aws-lc-rs`, the system's certificates through
`rustls-platform-verifier`), HTTP/1.1, no gzip; the Cargo feature `ureq` is now `reqwest`.
`Fetch` stays sync (PLAN.md D2). Redirects: at most 5, and a policy refuses any hop from
HTTPS to plain HTTP before it is followed (`ureq` checked the history afterwards). The
stall timeout is `reqwest`'s timeout, which bounds the wait for the response and each read
of the body. **Why**: the user asked for `reqwest`, the client gaki and most of the
ecosystem use. **Alternatives**: the async client (an async `Fetch` and a tokio runtime in
sruman: a bigger change for nothing sruman needs yet; the pros and cons went to the user,
who chose blocking); keeping `ureq`. **Cost**: the release binary grows from 6.42 MB to
7.47 MB (+16 %; hyper and a tokio runtime that the blocking client runs on a thread); the
system's certificates replace the bundled webpki roots.


## 2026-12-22 Requirements name the major only

**Decision** (the user): dependency requirements in the `Cargo.toml` files name the major
only: `"1.2.3"` and `"1.2"` become `"1"`; before 1.0 the minor (`"0.32"`); `0.0.z`
requirements and those with an operator (`=`, `~`, ranges) are unchanged. **Why**: the
user's choice: an update within a major changes only `Cargo.lock`, which keeps the exact
versions; the manifests change for a new major. **Alternatives**: full `x.y.z`
requirements (every update edits the manifests). **Cost**: the manifests no longer state
the lowest version the code works with; a minimal-versions resolution could pick a release
without an API the code uses.

## 2026-12-24 `sruman steam link` accepts `rt=build` and `--current`

**Decision** (the user, through the QA selector): `sruman steam link` keeps matching
Steam's own build by default (`LinkTarget::MatchSteam`), and adds explicit target
selection: `rt=<build>` links Steam's slot to that installed build in the store, and
`--current` links the selected slots (all without arguments) to each runtime's `current`
installed build (still pointing the symlink directly at the concrete `<build_id>`
directory, never through `current`). `--current` cannot be combined with an explicit
`=build` pin. **Why**: lets users point Steam at newer or pinned store builds (for example
a newer `sniper`/`steamrt3` build installed by `sruman upgrade`) without changing the safe
default for `steamrt3c`, where Steam's startup verification can overwrite a mismatched
build in place. **Alternatives**: always linking to `current` by default (breaks the safe
D17 default for `steamrt3c` and risks Steam overwriting store builds on startup). **Cost**:
one extra flag (`--current`) or explicit `=build` pin when moving Steam to a newer store
build; Steam may still overwrite a mismatched client runtime on startup.
