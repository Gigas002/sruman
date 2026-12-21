//! Unified resolver: CLI > `config.toml` > built-in defaults.
//!
//! [`Settings`] is the only configuration type passed below `main`.

use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, time::Duration};

use sruman_core::{
    catalog::{Catalog, CatalogError},
    model,
    paths::{self, AppDirs, PathsError, XdgDirs},
    version::Channel,
};

use crate::config::{self, ColorChoice, ConfigError, LogLevel};

pub mod command;

pub use command::{Command, UsageError};

#[cfg(test)]
mod tests;

/// Daily app logs and run logs kept per game or profile, by default.
pub const DEFAULT_LOG_KEEP: usize = 10;
/// Installed builds kept per runtime by `clean`, by default.
pub const DEFAULT_KEEP_VERSIONS: usize = 2;
/// `stop`'s grace period between SIGTERM and SIGKILL, by default.
pub const DEFAULT_STOP_TIMEOUT_SECS: u64 = 5;

/// Values taken from the command line, already converted from `clap` types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    /// The command.
    pub command: Command,
    /// `--json`, on the commands that have it.
    pub json: bool,
    /// `-q`.
    pub quiet: bool,
    /// `--config <file>`.
    pub config: Option<PathBuf>,
    /// `--color`.
    pub color: Option<ColorChoice>,
    /// `-y`/`--yes`.
    pub yes: bool,
    /// `-v` count.
    pub verbose: u8,
}

impl CliOptions {
    /// `command` with every global option at its default.
    pub fn new(command: Command) -> Self {
        Self {
            command,
            json: false,
            quiet: false,
            config: None,
            color: None,
            yes: false,
            verbose: 0,
        }
    }
}

/// The process environment that settings depend on.
#[derive(Debug, Clone)]
pub struct Environment<F> {
    /// Usually `std::env::var_os`.
    pub lookup: F,
    /// The working directory.
    pub cwd: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Everything a command needs to know, resolved from the command line, `config.toml` and
/// the environment.
pub struct Settings {
    /// The command, with its paths resolved.
    pub command: Command,
    /// Where things are.
    pub dirs: Dirs,
    /// The built-in catalog with `[[runtime]]` applied.
    pub catalog: Catalog,
    /// The channel of each runtime.
    pub channels: Channels,
    /// Installed builds kept per runtime by `clean`.
    pub keep_versions: usize,
    /// Install a missing runtime at launch without asking (D12).
    pub auto_install: bool,
    /// For `execute` and `shell` without `-p`.
    pub default_profile: Option<String>,
    /// SIGTERM → SIGKILL grace period for `stop`.
    pub stop_timeout: Duration,
    /// How output looks.
    pub output: Output,
    /// Where logs go and how many are kept.
    pub logging: Logging,
    /// Absolute directories from `PATH`, for wrappers.
    pub search_path: Vec<PathBuf>,
    /// `$SHELL`, for shells in overlay mode.
    pub shell: Option<PathBuf>,
    /// `$VISUAL` or `$EDITOR` (may include arguments), for `profiles edit`.
    pub editor: Option<String>,
    /// `config.toml` still sets `steam_library`, which sruman ignores now.
    pub stale_steam_library: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// The directories sruman reads and writes.
pub struct Dirs {
    /// The home directory.
    pub home: PathBuf,
    /// The working directory, for run targets.
    pub cwd: PathBuf,
    /// The `config.toml` in use (it may not exist).
    pub config_file: PathBuf,
    /// XDG defaults: profiles, games file, store, caches, logs, locks.
    pub app: AppDirs,
    /// Where new prefixes go by default.
    pub prefix_root: PathBuf,
    /// `$XDG_DATA_HOME`, where Steam lives unless `~/.steam/root` says.
    pub data_home: PathBuf,
    /// `steam_dir` from `config.toml`, absolute.
    pub steam_dir: Option<PathBuf>,
}

/// The channel of each runtime.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Channels {
    /// The channel of every runtime without its own.
    pub default: Channel,
    /// The runtimes with their own channel.
    pub per_runtime: BTreeMap<String, Channel>,
}

impl Channels {
    /// `runtime`'s channel.
    pub fn get(&self, runtime: &str) -> Channel {
        self.per_runtime
            .get(runtime)
            .copied()
            .unwrap_or(self.default)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// How output looks.
pub struct Output {
    /// `auto` is decided against the terminal when printing.
    pub color: ColorChoice,
    /// `--json`.
    pub json: bool,
    /// `-q`.
    pub quiet: bool,
    /// Answer every `[Y/n]` with its default.
    pub yes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// The app log and the run logs.
pub struct Logging {
    /// The daily app log's level.
    pub level: LogLevel,
    /// Mirror the log to stderr at this level (`-v` debug, `-vv` trace).
    pub stderr: Option<LogLevel>,
    /// Where logs go.
    pub dir: PathBuf,
    /// Daily app logs, and run logs per game/profile, to keep.
    pub keep: usize,
}

#[derive(Debug, thiserror::Error)]
/// Settings that couldn't be resolved.
pub enum SettingsError {
    #[error(transparent)]
    /// An invocation clap accepts but sruman doesn't (exit 2).
    Usage(#[from] UsageError),

    #[error(transparent)]
    /// A base directory couldn't be found.
    Paths(#[from] PathsError),

    #[error(transparent)]
    /// `config.toml` couldn't be loaded.
    Config(#[from] ConfigError),

    #[error("{}: {}", path.display(), join_errors(.errors))]
    /// The `[[runtime]]` entries are invalid.
    Catalog {
        /// The config file.
        path: PathBuf,
        /// What's wrong with them.
        errors: Vec<CatalogError>,
    },

    #[error("{}: `{key}`: {message}", path.display())]
    /// A key in the config file has an invalid value.
    Invalid {
        /// The config file.
        path: PathBuf,
        /// The key.
        key: &'static str,
        /// What's wrong with it.
        message: String,
    },
}

fn join_errors(errors: &[CatalogError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

impl Settings {
    /// Resolves the settings from the command line and the environment, reading
    /// `config.toml`.
    pub fn resolve<F>(cli: CliOptions, env: Environment<F>) -> Result<Self, SettingsError>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let lookup = &env.lookup;
        let xdg = XdgDirs::from_lookup(lookup)?;
        let app = AppDirs::new(&xdg);

        let (config_file, required) = match &cli.config {
            Some(path) => (env.cwd.join(path), true),
            None => (app.config.join(config::FILE_NAME), false),
        };
        let file = config::load(&config_file, required)?.unwrap_or_default();
        let invalid = |key, message: String| SettingsError::Invalid {
            path: config_file.clone(),
            key,
            message,
        };

        if let Some(profile) = &file.default_profile {
            model::validate_name(profile).map_err(|err| invalid("default_profile", err))?;
        }
        for name in file.channels.keys() {
            sruman_core::version::validate_runtime_name(name)
                .map_err(|err| invalid("channels", err.to_string()))?;
        }
        let keep = file.log_keep.unwrap_or(DEFAULT_LOG_KEEP);
        if keep == 0 {
            return Err(invalid("log_keep", "must be at least 1".into()));
        }
        let prefix_root = match file.prefix_root.as_deref() {
            None => app.prefixes.clone(),
            Some(path) => {
                let expanded = paths::expand_tilde(path, &xdg.home);
                if !expanded.is_absolute() {
                    return Err(invalid(
                        "prefix_root",
                        format!("must be absolute or start with `~`, got {}", path.display()),
                    ));
                }
                expanded
            }
        };
        let absolute = |key, path: Option<&std::path::Path>| match path {
            None => Ok(None),
            Some(path) => {
                let expanded = paths::expand_tilde(path, &xdg.home);
                if expanded.is_absolute() {
                    Ok(Some(expanded))
                } else {
                    Err(invalid(
                        key,
                        format!("must be absolute or start with `~`, got {}", path.display()),
                    ))
                }
            }
        };
        let steam_dir = absolute("steam_dir", file.steam_dir.as_deref())?;
        let catalog = Catalog::builtin()
            .with_overrides(&file.runtime)
            .map_err(|errors| SettingsError::Catalog {
                path: config_file.clone(),
                errors,
            })?;

        let ctx = command::Context {
            cwd: &env.cwd,
            home: &xdg.home,
            default_profile: file.default_profile.as_deref(),
        };
        let command = cli.command.resolve(&ctx)?;

        let stderr = match cli.verbose {
            0 => None,
            1 => Some(LogLevel::Debug),
            _ => Some(LogLevel::Trace),
        };
        let file_level = file.log_level.unwrap_or_default();

        let color = match cli.color.or(file.color).unwrap_or_default() {
            ColorChoice::Auto if lookup("NO_COLOR").is_some_and(|v| !v.is_empty()) => {
                ColorChoice::Never
            }
            color => color,
        };
        let search_path = lookup("PATH")
            .map(|path| {
                std::env::split_paths(&path)
                    .filter(|dir| dir.is_absolute())
                    .collect()
            })
            .unwrap_or_default();
        let shell = lookup("SHELL")
            .map(PathBuf::from)
            .filter(|shell| !shell.as_os_str().is_empty());
        let editor = ["VISUAL", "EDITOR"].into_iter().find_map(|var| {
            lookup(var)
                .map(|value| value.to_string_lossy().trim().to_owned())
                .filter(|value| !value.is_empty())
        });

        Ok(Self {
            command,
            catalog,
            channels: Channels {
                default: file.channel.unwrap_or_default(),
                per_runtime: file.channels,
            },
            keep_versions: file.keep_versions.unwrap_or(DEFAULT_KEEP_VERSIONS),
            auto_install: file.auto_install.unwrap_or(false),
            default_profile: file.default_profile,
            stop_timeout: Duration::from_secs(
                file.stop_timeout_secs.unwrap_or(DEFAULT_STOP_TIMEOUT_SECS),
            ),
            output: Output {
                color,
                json: cli.json,
                quiet: cli.quiet,
                yes: cli.yes,
            },
            logging: Logging {
                level: stderr.map_or(file_level, |level| level.max(file_level)),
                stderr,
                dir: app.logs.clone(),
                keep,
            },
            search_path,
            shell,
            editor,
            stale_steam_library: file.steam_library.is_some(),
            dirs: Dirs {
                home: xdg.home,
                cwd: env.cwd,
                config_file,
                app,
                prefix_root,
                data_home: xdg.data_home,
                steam_dir,
            },
        })
    }
}
