# The crates

Every crate of sruman, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first. The
template's `scripts/check_crates.py` (the `crates` gate) checks every manifest against the
table and the diagram below. The layers and why they exist are in
[ARCHITECTURE.md](../docs/ARCHITECTURE.md) §1 and §14; how they map onto this repository,
its §0.

The crates sit in `crates/`, each in the folder of its name.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph l0 [Frontends: binaries]
        sruman[sruman]
    end
    subgraph l1 [Domain and use cases]
        sruman_core[sruman-core]
    end

    sruman --> sruman_core
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `sruman-core` |  |  | `reqwest`, `serde_json`, `toml` |
| `sruman` | `sruman-core` |  | `clap`, `serde_json`, `toml`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor or a bus). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `clap`, `crossterm`, `dirs`, `ratatui`, `reqwest`, `serde_json`, `toml`, `tracing-subscriber`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `sruman-core` | Domain and use cases | Steam Linux Runtimes: catalog, fetching, installing, syncing, overlays, prefixes, launching through profiles | argument parsing, logging setup |
| `sruman` | Frontend | The binary: cli, config, settings, logger, output | runtime logic |

**Headless first**: everything sruman does runs without a UI, so every frontend and the
tests share it and behave the same; a frontend only reads input and draws.
