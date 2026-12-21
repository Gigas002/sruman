# sruman-core

Steam Linux Runtime management: the runtime catalog and store, syncing and installing
builds, profiles and prefixes, and the commands that launch games in them. It never parses
a command line, starts logging or reads a config file; callers pass resolved values in.
Its API is shaped for lootrs and gaki as well ([docs/PLAN.md](../../docs/PLAN.md),
"Library API sketch").

May depend on: no other crate of this workspace; restricted libraries: `reqwest`,
`serde_json`, `toml` ([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `catalog` | The runtimes sruman can install: the built-in table and `[[runtime]]` overrides |
| `version` | Build ids, runtime references, channels |
| `sync` | The local sync index of Valve's server (feature `download`) |
| `fetch` | HTTP behind the `Fetch` trait, `reqwest` by default (feature `download`) |
| `install` | Install transactions: resolve, download, extract, commit (feature `download`) |
| `store` | The installed builds, their locks and their removal |
| `manifest`, `mtree` | A build's package list; its file list and verification |
| `model` | Games and profiles (`games.toml`, `profiles/*.toml`) |
| `prefix` | Prefixes: a game's private `$HOME`, and their locks |
| `launch` | A game, executable or shell plus a profile, as a command line |
| `overlay` | Overlay mode: the game on the host with a runtime's libraries |
| `process` | Running sessions (`status`) and stopping them (`stop`) |
| `steam`, `umu` | Steam's own runtimes as links into the store; runtimes for umu |
| `diag` | Doctor checks (feature `diag`) |
| `paths` | XDG base directories |
| `progress` | Progress reports and cancellation |
