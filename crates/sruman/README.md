# sruman

The `sruman` command line, the frontend of [sruman-core](../sruman-core/README.md): it
parses the command line, resolves the settings, logs, prints, and supervises the games it
starts. Its modules are a library target only so its integration tests can reach them.

May depend on: `sruman-core`; restricted libraries: `clap`, `serde_json`, `toml`,
`tracing-subscriber` ([docs/CRATES.md](../../docs/CRATES.md)).

| Module | What |
| ------ | ---- |
| `cli` | The command line (clap) |
| `config` | `config.toml` |
| `settings` | The command line, `config.toml` and the environment resolved into `Settings` |
| `logger` | The daily app log and `-v` on stderr |
| `output` | The printer: headings, tables, JSON, prompts, progress |
| `app` | One handler per command, and the supervisor that runs games and keeps their logs |
