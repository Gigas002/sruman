//! `config.toml` discovery, reading and deserialization.
//!
//! Every key is optional; precedence and defaults are applied in
//! `settings`. Unknown keys are an error, so a typo never silently does
//! nothing.

use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use sruman_core::{catalog::RuntimeOverride, version::Channel};

#[cfg(test)]
mod tests;

/// The config file's name, in sruman's config directory.
pub const FILE_NAME: &str = "config.toml";

/// Raw contents of `config.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileConfig {
    /// The daily app log's level.
    pub log_level: Option<LogLevel>,
    /// Daily app logs and run logs per game/profile to keep.
    pub log_keep: Option<usize>,
    /// Profile for `execute` and `shell` without `-p`.
    pub default_profile: Option<String>,
    /// The channel of every runtime without one in `[channels]`.
    pub channel: Option<Channel>,
    /// Per-runtime channels, `[channels] sniper = "beta"`.
    #[serde(default)]
    pub channels: BTreeMap<String, Channel>,
    /// Installed builds kept per runtime by `clean`.
    pub keep_versions: Option<usize>,
    /// Install a missing runtime at launch without asking (D12).
    pub auto_install: Option<bool>,
    /// `auto`, `always` or `never`.
    pub color: Option<ColorChoice>,
    /// Where new prefixes go.
    pub prefix_root: Option<PathBuf>,
    /// Steam's root folder, for `sruman steam`; found by itself without.
    pub steam_dir: Option<PathBuf>,
    /// Ignored, with a warning: `steam relocate` and its library moved to
    /// gaki (`gaki-cli steam relocate`). Still read so a config that sets it
    /// loads.
    pub steam_library: Option<PathBuf>,
    /// SIGTERM → SIGKILL grace period for `stop`.
    pub stop_timeout_secs: Option<u64>,
    /// `[[runtime]]` catalog extensions and overrides (D8).
    #[serde(default)]
    pub runtime: Vec<RuntimeOverride>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
/// How much the app log records.
pub enum LogLevel {
    /// Errors only.
    Error,
    /// Warnings and errors.
    Warn,
    #[default]
    /// What sruman does, and the above.
    Info,
    /// Detail for debugging.
    Debug,
    /// Everything.
    Trace,
}

impl LogLevel {
    /// The level as `config.toml` spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

/// `--color` / `color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorChoice {
    /// Colors when stdout is a terminal and `NO_COLOR` is unset.
    #[default]
    Auto,
    /// Always colors.
    Always,
    /// Never colors.
    Never,
}

#[derive(Debug, thiserror::Error)]
/// A `config.toml` that couldn't be loaded.
pub enum ConfigError {
    #[error("failed to read {}: {source}", path.display())]
    /// It couldn't be read.
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },

    #[error("invalid {}: {source}", path.display())]
    /// It isn't valid TOML or has unknown keys.
    Parse {
        /// The file.
        path: PathBuf,
        /// Why.
        source: toml::de::Error,
    },
}

/// Loads `path`. A missing file is `Ok(None)` unless `required` (an
/// explicit `--config`).
pub fn load(path: &Path, required: bool) -> Result<Option<FileConfig>, ConfigError> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound && !required => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };

    parse(&content)
        .map(Some)
        .map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
}

/// Parses `config.toml` contents.
pub fn parse(content: &str) -> Result<FileConfig, toml::de::Error> {
    toml::from_str(content)
}
