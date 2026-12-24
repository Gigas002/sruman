//! What an invocation does: one [`Command`] per row of the CLI tables in
//! `docs/PLAN.md`. `cli` builds it from clap's parse (which already checked
//! options, runtime refs and names); [`Command::resolve`] fills in what
//! needs the environment: paths against the working directory, and
//! `default_profile` for `execute` and `shell` without `-p`.

use std::path::{Path, PathBuf};

use sruman_core::{
    model::{self, SlrMode},
    paths,
    version::RuntimeRef,
};

#[cfg(test)]
mod tests;

/// One command, with its own options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `sync [--force]`.
    #[cfg(feature = "download")]
    Sync {
        /// `--force`: fetch even if the index is fresh.
        force: bool,
    },
    /// `install <rt>[=build]…`.
    #[cfg(feature = "download")]
    Install {
        /// The runtimes, each with an optional build.
        targets: Vec<RuntimeRef>,
        /// `--needed`: skip what's installed already.
        needed: bool,
        /// `--download-only`: download without installing.
        download_only: bool,
    },
    /// `upgrade [rt…]`; empty upgrades every installed runtime.
    #[cfg(feature = "download")]
    Upgrade {
        /// The runtimes; empty upgrades every installed one.
        targets: Vec<String>,
        /// `--sync`: refresh the index first.
        sync: bool,
        /// `--allow-downgrade`: go back to the channel's build when an installed one is newer.
        allow_downgrade: bool,
        /// `--download-only`: download without installing.
        download_only: bool,
    },
    /// `outdated [rt…]`.
    #[cfg(feature = "download")]
    Outdated {
        /// The runtimes; empty checks every installed one.
        targets: Vec<String>,
    },
    /// `remove <rt>[=build]…`.
    Remove {
        /// The runtimes, each with an optional build.
        targets: Vec<RuntimeRef>,
        /// Skip the profile check (a build in use is never removed).
        force: bool,
    },
    /// `search [regex…]`.
    #[cfg(feature = "download")]
    Search {
        /// The regular expressions to match.
        terms: Vec<String>,
        /// `--packages`: search the package manifests.
        packages: bool,
    },
    /// `info <rt>[=build]…`: installed builds, else the sync index.
    Info {
        /// The runtimes, each with an optional build.
        targets: Vec<RuntimeRef>,
        /// `--packages`: list the packages too.
        packages: bool,
    },
    /// `runtimes`: installed runtimes (`-q`: names only).
    Runtimes {
        /// Names only.
        quiet: bool,
    },
    /// `builds <rt>`: builds on the server.
    #[cfg(feature = "download")]
    Builds {
        /// The runtime.
        runtime: String,
    },
    /// `files <rt>[=build]`.
    Files {
        /// The runtime, with an optional build.
        runtime: RuntimeRef,
    },
    /// `verify [rt[=build]…]`; empty checks every installed build.
    Verify {
        /// The builds; empty checks every installed one.
        targets: Vec<RuntimeRef>,
        /// `--full`: content hashes.
        full: bool,
    },
    /// `clean [--all]`.
    #[cfg(feature = "download")]
    Clean {
        /// `--all`: also remove the old builds `keep_versions` allows.
        all: bool,
    },
    /// `import <archive|dir>…`; absolute after [`Command::resolve`].
    Import {
        /// The archives or directories.
        sources: Vec<PathBuf>,
        /// `--link`: link a directory instead of copying it.
        link: bool,
    },

    /// `run <game> [-- args…]`.
    Run(Run),
    /// `execute -p <profile> <path|program> [-- args…]`.
    Execute(Execute),
    /// `shell [-p <profile>]`; the profile is set after
    /// [`Command::resolve`].
    Shell {
        /// `-p`; `default_profile` after [`Command::resolve`].
        profile: Option<String>,
        /// `--debug`: pressure-vessel's debug shell.
        debug: bool,
    },
    /// `status`.
    Status,
    /// `stop <game|profile|pid>…`.
    Stop {
        /// Games, profiles or process ids.
        targets: Vec<String>,
    },
    /// `killall`.
    Killall,
    /// `list`: games.
    List,
    /// `show <game>`.
    Show {
        /// The game.
        game: String,
    },
    /// `check [game|profile…]`; empty checks everything.
    Check {
        /// Games or profiles; empty checks everything.
        targets: Vec<String>,
    },
    /// `logs <game> [--path]`.
    Logs {
        /// The game.
        game: String,
        /// `--path`: print the log's path only.
        path_only: bool,
    },
    /// `init <profile>`.
    Init {
        /// The profile.
        profile: String,
    },
    /// `profiles …`.
    Profiles(Profiles),
    /// `doctor [rt…]`, for the named runtimes or every installed one.
    #[cfg(feature = "diag")]
    Doctor {
        /// The runtimes; empty checks every installed one.
        runtimes: Vec<RuntimeRef>,
    },
    /// `steam …`.
    Steam(Steam),
    /// `provide-umu <rt>[=build] | --appid <id>`; exactly one is set.
    ProvideUmu {
        /// The runtime, with an optional build.
        runtime: Option<RuntimeRef>,
        /// `--appid`: the runtime of this Steam app.
        app_id: Option<u32>,
    },
}

/// `run <game>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The game, from `games.toml`.
    pub game: String,
    /// Arguments passed on to the game.
    pub args: Vec<String>,
    /// `-p`: another profile for this run.
    pub profile: Option<String>,
    /// Whether sruman waits for the game.
    pub mode: LaunchMode,
    /// `--debug`: pressure-vessel's debug shell instead of the game.
    pub debug: bool,
}

/// `execute <path|program>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execute {
    /// A path (absolute after [`Command::resolve`]), or a bare program name
    /// looked up in the runtime's `PATH`.
    pub target: PathBuf,
    /// Arguments passed on to the program.
    pub args: Vec<String>,
    /// `-p`, else `default_profile` (required after [`Command::resolve`]).
    pub profile: Option<String>,
    /// Whether sruman waits for the program.
    pub mode: LaunchMode,
    /// `--debug`: pressure-vessel's debug shell instead of the program.
    pub debug: bool,
}

/// How `run` and `execute` stay with the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LaunchMode {
    /// Start a detached supervisor and return (the default).
    #[default]
    Detach,
    /// `--wait`: supervise here, stream the output, exit with its code.
    Wait,
    /// The detached supervisor itself (hidden `--supervised`).
    Supervised,
}

impl LaunchMode {
    /// The mode for `--wait` and the hidden `--supervised`.
    pub fn new(wait: bool, supervised: bool) -> Self {
        match (wait, supervised) {
            (_, true) => Self::Supervised,
            (true, false) => Self::Wait,
            (false, false) => Self::Detach,
        }
    }
}

/// `steam …`: runtime names, all of Steam's when empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Steam {
    /// `steam status`.
    Status,
    /// `steam link`.
    Link {
        /// The runtimes, optionally `=build`; empty links all of Steam's.
        runtimes: Vec<RuntimeRef>,
        /// `--current`: link each runtime to its `current` installed build.
        current: bool,
    },
    /// `steam unlink`.
    Unlink {
        /// The runtimes; empty unlinks all of Steam's.
        runtimes: Vec<String>,
    },
    /// `steam verify`.
    Verify {
        /// The runtimes; empty checks all of Steam's.
        runtimes: Vec<String>,
        /// `--full`: content hashes.
        full: bool,
    },
    /// `steam clean`.
    Clean,
}

/// `profiles …`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Profiles {
    /// `profiles list`.
    List,
    /// `profiles show`.
    Show {
        /// The profile.
        name: String,
    },
    /// `profiles new`.
    New {
        /// The profile's name.
        name: String,
        /// The runtime, with an optional build.
        runtime: RuntimeRef,
        /// `--mode`: container or overlay.
        mode: SlrMode,
        /// Absolute after [`Command::resolve`]; `None` uses
        /// `prefix_root/<name>`.
        prefix: Option<PathBuf>,
    },
    /// `profiles edit`: opens the profile in the editor.
    Edit {
        /// The profile.
        name: String,
    },
    /// `profiles edit-games`: opens `games.toml` in the editor.
    EditGames,
    /// `profiles delete`.
    Delete {
        /// The profiles.
        names: Vec<String>,
        /// Also delete the prefix, unless shared or in use.
        prefix: bool,
    },
}

/// An invocation that's valid to clap but not here (exit 2).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct UsageError(pub String);

/// What resolution needs from outside the command line.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// The working directory, for relative paths.
    pub cwd: &'a Path,
    /// The home directory, for `~`.
    pub home: &'a Path,
    /// `default_profile` from `config.toml`.
    pub default_profile: Option<&'a str>,
}

impl Command {
    /// The command as typed, e.g. `profiles new`, for messages.
    pub fn name(&self) -> &'static str {
        match self {
            #[cfg(feature = "download")]
            Self::Sync { .. } => "sync",
            #[cfg(feature = "download")]
            Self::Install { .. } => "install",
            #[cfg(feature = "download")]
            Self::Upgrade { .. } => "upgrade",
            #[cfg(feature = "download")]
            Self::Outdated { .. } => "outdated",
            Self::Remove { .. } => "remove",
            #[cfg(feature = "download")]
            Self::Search { .. } => "search",
            Self::Info { .. } => "info",
            Self::Runtimes { .. } => "runtimes",
            #[cfg(feature = "download")]
            Self::Builds { .. } => "builds",
            Self::Files { .. } => "files",
            Self::Verify { .. } => "verify",
            #[cfg(feature = "download")]
            Self::Clean { .. } => "clean",
            Self::Import { .. } => "import",
            Self::Run(_) => "run",
            Self::Execute(_) => "execute",
            Self::Shell { .. } => "shell",
            Self::Status => "status",
            Self::Stop { .. } => "stop",
            Self::Killall => "killall",
            Self::List => "list",
            Self::Show { .. } => "show",
            Self::Check { .. } => "check",
            Self::Logs { .. } => "logs",
            Self::Init { .. } => "init",
            Self::Profiles(profiles) => match profiles {
                Profiles::List => "profiles list",
                Profiles::Show { .. } => "profiles show",
                Profiles::New { .. } => "profiles new",
                Profiles::Edit { .. } => "profiles edit",
                Profiles::EditGames => "profiles edit-games",
                Profiles::Delete { .. } => "profiles delete",
            },
            #[cfg(feature = "diag")]
            Self::Doctor { .. } => "doctor",
            Self::Steam(steam) => match steam {
                Steam::Status => "steam status",
                Steam::Link { .. } => "steam link",
                Steam::Unlink { .. } => "steam unlink",
                Steam::Verify { .. } => "steam verify",
                Steam::Clean => "steam clean",
            },
            Self::ProvideUmu { .. } => "provide-umu",
        }
    }

    /// Whether this starts a game, a program or a shell.
    pub fn is_launch(&self) -> bool {
        matches!(self, Self::Run(_) | Self::Execute(_) | Self::Shell { .. })
    }

    /// Makes paths absolute and fills in `default_profile`.
    pub fn resolve(self, ctx: &Context) -> Result<Self, UsageError> {
        Ok(match self {
            Self::Import { sources, link } => Self::Import {
                sources: sources.iter().map(|s| cli_path(s, ctx)).collect(),
                link,
            },
            Self::Execute(mut execute) => {
                if is_path(&execute.target) {
                    execute.target = cli_path(&execute.target, ctx);
                }
                execute.profile = Some(profile_or_default(execute.profile, ctx, "execute")?);
                Self::Execute(execute)
            }
            Self::Shell { profile, debug } => Self::Shell {
                profile: Some(profile_or_default(profile, ctx, "shell")?),
                debug,
            },
            Self::Profiles(Profiles::New {
                name,
                runtime,
                mode,
                prefix,
            }) => Self::Profiles(Profiles::New {
                name,
                runtime,
                mode,
                prefix: prefix.map(|p| cli_path(&p, ctx)),
            }),
            Self::Steam(Steam::Link { runtimes, current }) => {
                if current && let Some(pinned) = runtimes.iter().find(|r| r.is_pinned()) {
                    return Err(UsageError(format!(
                        "`--current` can't be combined with an explicit build (`{pinned}`)"
                    )));
                }
                for (i, a) in runtimes.iter().enumerate() {
                    if let Some(b) = runtimes
                        .get(i + 1..)
                        .into_iter()
                        .flatten()
                        .find(|b| b.name == a.name && b.build != a.build)
                    {
                        return Err(UsageError(format!(
                            "`{}` given twice with different targets (`{a}` and `{b}`)",
                            a.name
                        )));
                    }
                }
                Self::Steam(Steam::Link { runtimes, current })
            }
            other => other,
        })
    }
}

/// `-p`, else `default_profile`, else an error naming both.
fn profile_or_default(
    profile: Option<String>,
    ctx: &Context,
    command: &str,
) -> Result<String, UsageError> {
    match (profile, ctx.default_profile) {
        (Some(profile), _) => Ok(profile),
        (None, Some(profile)) => {
            model::validate_name(profile).map_err(UsageError)?;
            Ok(profile.to_owned())
        }
        (None, None) => Err(UsageError(format!(
            "{command} needs a profile: -p <profile>, or default_profile in config.toml"
        ))),
    }
}

/// A path rather than a program name: it has a `/` or starts with `~`.
fn is_path(target: &Path) -> bool {
    target.components().count() > 1 || target.is_absolute() || target.starts_with("~")
}

/// A path from the command line: `~` expanded (for quoted ones), relative
/// to the working directory.
fn cli_path(path: &Path, ctx: &Context) -> PathBuf {
    ctx.cwd.join(paths::expand_tilde(path, ctx.home))
}
