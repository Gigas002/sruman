//! Per-run logs, in lootrs' layout and format:
//!
//! ```text
//! <logs>/games/<game>/<stamp>.log     # one per run
//! <logs>/games/<game>/latest.log      # link to the newest
//! <logs>/exec/<profile>/…             # `execute`
//! <logs>/init/<profile>/…             # `init`
//! ```
//!
//! Logs are `0600`: they hold the environment sruman set.

use std::{
    fs::{File, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(test)]
mod tests;

/// The link to the newest run log, in each log folder.
pub const LATEST: &str = "latest.log";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Whose run a log is for.
pub enum RunKind<'a> {
    /// `run <game>`.
    Game(&'a str),
    /// `execute`, with this profile.
    Execute(&'a str),
    /// `init`, of this profile.
    Init(&'a str),
}

impl RunKind<'_> {
    /// The directory of this game's or profile's logs.
    pub fn dir(&self, logs: &Path) -> PathBuf {
        let (group, name) = match self {
            Self::Game(name) => ("games", name),
            Self::Execute(name) => ("exec", name),
            Self::Init(name) => ("init", name),
        };
        logs.join(group).join(name)
    }
}

/// Creates `<stamp>.log` (`<stamp>-2.log`, … within one second), keeps at
/// most `keep` logs counting the new one, and points `latest.log` at it.
pub fn create(logs: &Path, kind: RunKind, stamp: &str, keep: usize) -> io::Result<(File, PathBuf)> {
    let dir = kind.dir(logs);
    sruman_core::paths::private_dir(&dir)?;
    prune(&dir, keep.saturating_sub(1))?;
    // After the newest log of this second, never in a gap left by pruning.
    let first = list(&dir)?
        .iter()
        .map(|log| age(log))
        .filter(|(log_stamp, _)| *log_stamp == stamp)
        .map(|(_, n)| n.saturating_add(1))
        .max()
        .unwrap_or(1);
    for n in first.. {
        let stem = match n {
            1 => stamp.to_owned(),
            n => format!("{stamp}-{n}"),
        };
        let path = dir.join(format!("{stem}.log"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => {
                link_latest(&dir, &path)?;
                return Ok((file, path));
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
    }
    unreachable!("an unbounded range")
}

/// The newest log of `kind`, through `latest.log`.
pub fn latest(logs: &Path, kind: RunKind) -> Option<PathBuf> {
    let link = kind.dir(logs).join(LATEST);
    let target = std::fs::read_link(&link).ok()?;
    let path = link.parent()?.join(target);
    path.is_file().then_some(path)
}

/// Deletes the oldest logs until at most `keep` remain.
fn prune(dir: &Path, keep: usize) -> io::Result<()> {
    let logs = list(dir)?;
    for log in &logs[..logs.len().saturating_sub(keep)] {
        std::fs::remove_file(log)?;
    }
    Ok(())
}

/// The run logs in `dir`, oldest first.
fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut logs: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "log")
                && path.file_name().is_some_and(|name| name != LATEST)
                && !path.is_symlink()
        })
        .collect();
    logs.sort_by(|a, b| age(a).cmp(&age(b)));
    Ok(logs)
}

/// Sort key, oldest first: the stamp (`YYYYMMDD-HHMMSS` sorts as text),
/// then the `-2`, `-3`, … of runs in the same second.
fn age(log: &Path) -> (&str, u32) {
    let stem = log
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    match stem.rsplit_once('-') {
        Some((stamp, n)) if stamp.contains('-') => match n.parse() {
            Ok(n) => (stamp, n),
            Err(_) => (stem, 1),
        },
        _ => (stem, 1),
    }
}

/// Repoints `latest.log` (a relative link) at `target` atomically.
fn link_latest(dir: &Path, target: &Path) -> io::Result<()> {
    // Unique per process and call: two runs starting together must not
    // remove each other's temporary link.
    static LINKS: AtomicU64 = AtomicU64::new(0);
    let name = target.file_name().unwrap_or_default();
    let tmp = dir.join(format!(
        ".latest.log.{}.{}.tmp",
        std::process::id(),
        LINKS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_file(&tmp);
    std::os::unix::fs::symlink(name, &tmp)?;
    std::fs::rename(&tmp, dir.join(LATEST)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}
