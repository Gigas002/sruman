use std::fs;

use super::*;
use crate::store::tests::fake_container;

struct World {
    /// Builds' holds are checked, so none may overlap a test that spawns
    /// processes (see `test_lock`).
    _spawn: std::sync::RwLockReadGuard<'static, ()>,
    store: Store,
    catalog: Catalog,
    steam: Steam,
    tmp: tempfile::TempDir,
}

impl World {
    /// A Steam with its client runtime and steamrt4 in its root library.
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Steam");
        fs::create_dir_all(root.join("steamapps/common")).unwrap();
        let w = Self {
            _spawn: crate::test_lock::checks(),
            store: Store::open(tmp.path().join("runtimes")),
            catalog: Catalog::builtin(),
            steam: Steam::at(&root, tmp.path().join("steam.pid")),
            tmp,
        };
        w.steam_copy(&root.join(CLIENT_DIR), "steamrt3c", "3c.0.1");
        w.steam_copy(
            &root.join("steamapps/common/SteamLinuxRuntime_4"),
            "steamrt4",
            "4.0.1",
        );
        w
    }

    /// Steam's copy of a runtime, with an old platform left from an update
    /// and pressure-vessel's `var/`.
    fn steam_copy(&self, dir: &Path, name: &str, build: &str) {
        fs::create_dir_all(dir).unwrap();
        fake_container(dir, name, build);
        fs::create_dir_all(dir.join(format!("{name}_platform_0.0.1/files"))).unwrap();
        fs::create_dir_all(dir.join("var/tmp-1")).unwrap();
    }

    fn slot(&self, runtime: &str) -> Slot {
        self.steam
            .slots()
            .into_iter()
            .find(|slot| slot.runtime == runtime)
            .unwrap()
    }

    fn link(&self, runtime: &str) -> Linked {
        self.steam
            .link(&self.store, &self.catalog, &self.slot(runtime))
            .unwrap()
    }

    fn install_in_store(&self, name: &str, build: &str) -> Installed {
        let dir = self.tmp.path().join(format!("src-{name}-{build}"));
        self.steam_copy(&dir, name, build);
        let lock = self.store.lock().unwrap();
        import::import(
            &self.store,
            &lock,
            &self.catalog,
            &dir,
            None,
            ImportMode::Copy,
        )
        .unwrap()
    }
}

fn id(text: &str) -> BuildId {
    text.parse().unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn libraries_come_from_libraryfolders_vdf() {
    let w = World::new();
    let other = w.tmp.path().join("games");
    fs::create_dir_all(other.join("steamapps/common")).unwrap();
    w.steam_copy(
        &other.join("steamapps/common/SteamLinuxRuntime_soldier"),
        "soldier",
        "2.0.1",
    );
    let root = w.steam.root().display().to_string();
    fs::write(
        w.steam.root().join("steamapps/libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{root}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"2\"\n\t{{\n\t\t\"path\"\t\t\"/nowhere\"\n\t}}\n}}\n",
            other.display()
        ),
    )
    .unwrap();
    assert_eq!(w.steam.libraries(), [w.steam.root().to_path_buf(), other]);
    let slots: Vec<_> = w
        .steam
        .slots()
        .into_iter()
        .map(|s| (s.runtime, s.client))
        .collect();
    assert_eq!(
        slots,
        [
            ("steamrt3c".to_owned(), true),
            ("steamrt4".to_owned(), false),
            ("soldier".to_owned(), false)
        ]
    );
}

#[test]
fn library_paths_unescape_backslashes() {
    assert_eq!(
        library_paths("\t\t\"path\"\t\t\"/a\\\\b\"\n\"label\"\t\"\"\n"),
        [PathBuf::from("/a\\b")]
    );
}

#[test]
fn relative_library_paths_are_ignored() {
    assert_eq!(
        library_paths("\"path\"\t\"games\"\n\"path\"\t\"/games\"\n"),
        [PathBuf::from("/games")]
    );
}

#[test]
fn a_library_under_two_names_is_listed_once() {
    let w = World::new();
    // The root's steamapps moved into a folder Steam also lists.
    let moved = w.tmp.path().join("games");
    fs::create_dir_all(&moved).unwrap();
    let root = w.steam.root();
    fs::rename(root.join("steamapps"), moved.join("steamapps")).unwrap();
    symlink(moved.join("steamapps"), root.join("steamapps")).unwrap();
    fs::write(
        root.join("steamapps/libraryfolders.vdf"),
        format!(
            "\"path\"\t\"{}\"\n\"path\"\t\"{}\"\n",
            root.display(),
            moved.display()
        ),
    )
    .unwrap();
    let runtimes: Vec<_> = w.steam.slots().into_iter().map(|s| s.runtime).collect();
    assert_eq!(runtimes, ["steamrt3c", "steamrt4"]);
}

#[test]
fn link_takes_over_steams_copy() {
    let w = World::new();
    let slot = w.slot("steamrt4");
    assert_eq!(
        slot.state(&w.store).unwrap(),
        State::Copy(Some(id("4.0.1")))
    );
    let linked = w.link("steamrt4");
    assert!(linked.changed && linked.imported && linked.damaged.is_none());
    assert_eq!(linked.build.build, id("4.0.1"));
    assert_eq!(fs::read_link(&slot.path).unwrap(), linked.build.dir);
    assert_eq!(
        slot.state(&w.store).unwrap(),
        State::Linked(linked.build.clone())
    );
    // Neither pressure-vessel's scratch space nor the old platform came along.
    assert_eq!(
        names(&linked.build.dir),
        [
            "VERSIONS.txt",
            "mtree.txt.gz",
            "run",
            "steamrt4_platform_4.0.1"
        ]
    );
    assert!(
        names(slot.path.parent().unwrap())
            .iter()
            .all(|n| !n.starts_with('.'))
    );
    // Linking again changes nothing.
    let again = w.link("steamrt4");
    assert!(!again.changed && !again.imported);
    // A link through `current` is pinned to the build.
    fs::remove_file(&slot.path).unwrap();
    symlink(
        linked.build.dir.parent().unwrap().join("current"),
        &slot.path,
    )
    .unwrap();
    assert_eq!(
        slot.state(&w.store).unwrap(),
        State::Linked(linked.build.clone())
    );
    assert!(w.link("steamrt4").changed);
    assert_eq!(fs::read_link(&slot.path).unwrap(), linked.build.dir);
    assert_eq!(
        w.steam.linked(&w.store),
        [(slot.clone(), linked.build.clone())]
    );
}

#[test]
fn link_uses_an_installed_build() {
    let w = World::new();
    let dir = w.tmp.path().join("elsewhere");
    w.steam_copy(&dir, "steamrt3c", "3c.0.1");
    let lock = w.store.lock().unwrap();
    let installed =
        import::import(&w.store, &lock, &w.catalog, &dir, None, ImportMode::Copy).unwrap();
    drop(lock);
    let linked = w.link("steamrt3c");
    assert!(linked.changed && !linked.imported);
    assert_eq!(linked.build, installed);
    assert_eq!(w.store.installed_of("steamrt3c").unwrap().len(), 1);
}

#[test]
fn an_update_through_the_link_is_imported_and_relinked() {
    let w = World::new();
    let old = w.link("steamrt4").build;
    // Steam updates the runtime in place, through the link.
    fake_container(&old.dir, "steamrt4", "4.0.2");
    let slot = w.slot("steamrt4");
    assert_eq!(
        slot.state(&w.store).unwrap(),
        State::Changed {
            build: old.clone(),
            now: Some(id("4.0.2"))
        }
    );
    // Still kept by clean and remove until it's relinked.
    assert_eq!(w.steam.linked(&w.store).len(), 1);
    let linked = w.link("steamrt4");
    assert!(linked.changed && linked.imported);
    assert_eq!(linked.build.build, id("4.0.2"));
    assert_eq!(linked.damaged, Some(old.clone()));
    // 4.0.2 is `current` now; the old build is the one Steam wrote over.
    let over: Vec<_> = rewritten(&w.store)
        .unwrap()
        .into_iter()
        .map(|b| b.as_ref())
        .collect();
    assert_eq!(over, [old.as_ref()]);
    assert_eq!(fs::read_link(&slot.path).unwrap(), linked.build.dir);
    assert_eq!(
        names(&linked.build.dir),
        [
            "VERSIONS.txt",
            "mtree.txt.gz",
            "run",
            "steamrt4_platform_4.0.2"
        ]
    );
}

#[test]
fn a_damaged_copy_is_left_alone() {
    let w = World::new();
    let slot = w.slot("steamrt4");
    fs::write(slot.path.join("run"), "truncated").unwrap();
    let err = w.steam.link(&w.store, &w.catalog, &slot).unwrap_err();
    assert!(matches!(err, SteamError::Damaged { count: 1, .. }), "{err}");
    assert!(
        !fs::symlink_metadata(&slot.path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn unlink_puts_a_copy_back() {
    let w = World::new();
    let slot = w.slot("steamrt3c");
    let build = w.link("steamrt3c").build;
    assert!(w.steam.unlink(&w.store, &slot).unwrap());
    let meta = fs::symlink_metadata(&slot.path).unwrap();
    assert!(meta.is_dir() && !meta.file_type().is_symlink());
    assert_eq!(names(&slot.path), names(&build.dir));
    assert_eq!(
        slot.state(&w.store).unwrap(),
        State::Copy(Some(id("3c.0.1")))
    );
    // The build stays installed; a second unlink has nothing to do.
    assert!(build.dir.is_dir());
    assert!(!w.steam.unlink(&w.store, &slot).unwrap());
    assert!(w.steam.linked(&w.store).is_empty());
}

#[test]
fn a_foreign_link_is_refused() {
    let w = World::new();
    let slot = w.slot("steamrt4");
    fs::remove_dir_all(&slot.path).unwrap();
    symlink("/nowhere", &slot.path).unwrap();
    assert_eq!(
        slot.state(&w.store).unwrap(),
        State::Foreign("/nowhere".into())
    );
    for err in [
        w.steam.link(&w.store, &w.catalog, &slot).unwrap_err(),
        w.steam.unlink(&w.store, &slot).unwrap_err(),
    ] {
        assert!(matches!(err, SteamError::Foreign { .. }), "{err}");
    }
}

#[test]
fn a_stale_pid_file_isnt_a_running_steam() {
    let w = World::new();
    assert!(!w.steam.running());
    // This test process isn't called `steam`.
    fs::write(
        w.tmp.path().join("steam.pid"),
        std::process::id().to_string(),
    )
    .unwrap();
    assert!(!w.steam.running());
}

#[test]
fn locate_prefers_the_configured_dir() {
    let w = World::new();
    let home = w.tmp.path().join("home");
    let data = w.tmp.path().join("data");
    assert!(Steam::locate(None, &home, &data).is_none());
    fs::create_dir_all(home.join(".steam")).unwrap();
    symlink(w.steam.root(), home.join(".steam/root")).unwrap();
    let found = Steam::locate(None, &home, &data).unwrap();
    assert_eq!(found.root(), fs::canonicalize(w.steam.root()).unwrap());
    assert!(Steam::locate(Some(&data), &home, &data).is_none());
}

#[test]
fn link_to_current_repoints_linked_slot_and_replaces_copy() {
    let w = World::new();
    let old = w.link("steamrt4").build;
    let newer = w.install_in_store("steamrt4", "4.0.2");
    assert!(newer.is_current);

    let slot = w.slot("steamrt4");
    // Default MatchSteam keeps the linked build.
    let same = w.link("steamrt4");
    assert!(!same.changed);
    assert_eq!(same.build.build, old.build);

    // LinkTarget::Current switches to the newest installed build, pointing
    // directly at its build directory (never `current`).
    let moved = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap();
    assert!(moved.changed && !moved.imported && moved.damaged.is_none());
    assert_eq!(moved.build.build, id("4.0.2"));
    assert_eq!(fs::read_link(&slot.path).unwrap(), newer.dir);

    // Calling again is a no-op.
    let again = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap();
    assert!(!again.changed && !again.imported);

    // Replacing Steam's copy directly skips importing Steam's old build.
    let client_new = w.install_in_store("steamrt3c", "3c.0.2");
    let client_slot = w.slot("steamrt3c");
    let linked = w
        .steam
        .link_to(&w.store, &w.catalog, &client_slot, &LinkTarget::Current)
        .unwrap();
    assert!(linked.changed && !linked.imported);
    assert_eq!(linked.build.build, id("3c.0.2"));
    assert_eq!(fs::read_link(&client_slot.path).unwrap(), client_new.dir);
    assert_eq!(w.store.installed_of("steamrt3c").unwrap().len(), 1);
}

#[test]
fn link_to_explicit_build_pins_downgrades_and_errors_when_missing() {
    let w = World::new();
    let slot = w.slot("steamrt4");
    // Runtime not installed in store yet: Current fails and leaves copy alone.
    let err = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap_err();
    assert!(
        matches!(err, SteamError::Store(StoreError::NotInstalled { .. })),
        "{err}"
    );
    assert!(matches!(slot.state(&w.store).unwrap(), State::Copy(_)));

    let b1 = w.install_in_store("steamrt4", "4.0.1");
    let b2 = w.install_in_store("steamrt4", "4.0.2");

    let linked = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Build(id("4.0.2")))
        .unwrap();
    assert!(linked.changed && !linked.imported);
    assert_eq!(fs::read_link(&slot.path).unwrap(), b2.dir);

    // Can move back to an older installed build.
    let down = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Build(id("4.0.1")))
        .unwrap();
    assert!(down.changed && !down.imported);
    assert_eq!(fs::read_link(&slot.path).unwrap(), b1.dir);

    // Missing build leaves the slot where it was.
    let err = w
        .steam
        .link_to(
            &w.store,
            &w.catalog,
            &slot,
            &LinkTarget::Build(id("4.0.99")),
        )
        .unwrap_err();
    assert!(
        matches!(err, SteamError::Store(StoreError::BuildMissing { .. })),
        "{err}"
    );
    assert_eq!(fs::read_link(&slot.path).unwrap(), b1.dir);
}

#[test]
fn link_to_checks_damaged_rewritten_changed_foreign_and_in_use() {
    let w = World::new();
    let old = w.link("steamrt4").build;
    let newer = w.install_in_store("steamrt4", "4.0.2");
    let slot = w.slot("steamrt4");

    // Damaged target build is refused without moving the slot.
    fs::write(newer.dir.join("run"), "corrupt").unwrap();
    let err = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap_err();
    assert!(matches!(err, SteamError::Damaged { count: 1, .. }), "{err}");
    assert_eq!(fs::read_link(&slot.path).unwrap(), old.dir);

    // A clean newer build works, including from a Changed slot (reporting the
    // overwritten old build as damaged).
    let clean = w.install_in_store("steamrt4", "4.0.3");
    fake_container(&old.dir, "steamrt4", "4.0.9");
    let moved = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap();
    assert!(moved.changed && !moved.imported);
    assert_eq!(moved.build.build, id("4.0.3"));
    assert_eq!(moved.damaged.as_ref().map(|b| &b.build), Some(&old.build));
    assert_eq!(fs::read_link(&slot.path).unwrap(), clean.dir);

    // Linking directly to the rewritten build is refused.
    let err = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Build(id("4.0.1")))
        .unwrap_err();
    assert!(matches!(err, SteamError::Damaged { count: 0, .. }), "{err}");
    assert_eq!(fs::read_link(&slot.path).unwrap(), clean.dir);

    // A slot whose linked build is in use by pressure-vessel is refused.
    // An unopenable `var/tmp-*/.ref` counts as in use (see `held_by_pressure_vessel`).
    let ref_path = clean.dir.join("var/tmp-run/.ref");
    fs::create_dir_all(&ref_path).unwrap();
    let b4 = w.install_in_store("steamrt4", "4.0.4");
    let err = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap_err();
    assert!(matches!(err, SteamError::InUse(_)), "{err}");
    assert_eq!(fs::read_link(&slot.path).unwrap(), clean.dir);
    fs::remove_dir(&ref_path).unwrap();
    let moved = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap();
    assert!(moved.changed && moved.build.build == id("4.0.4"));
    assert_eq!(fs::read_link(&slot.path).unwrap(), b4.dir);

    // Foreign link is still refused.
    fs::remove_file(&slot.path).unwrap();
    symlink("/nowhere", &slot.path).unwrap();
    let err = w
        .steam
        .link_to(&w.store, &w.catalog, &slot, &LinkTarget::Current)
        .unwrap_err();
    assert!(matches!(err, SteamError::Foreign { .. }), "{err}");
}
