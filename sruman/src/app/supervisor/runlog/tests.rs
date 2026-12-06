use super::*;

#[test]
fn layout_rotation_and_latest() {
    let logs = tempfile::tempdir().unwrap();
    let kind = RunKind::Game("hk");
    assert_eq!(latest(logs.path(), kind), None);
    let (_, first) = create(logs.path(), kind, "20261122-100000", 2).unwrap();
    assert_eq!(first, logs.path().join("games/hk/20261122-100000.log"));
    let (_, second) = create(logs.path(), kind, "20261122-100000", 2).unwrap();
    assert_eq!(second, logs.path().join("games/hk/20261122-100000-2.log"));
    assert_eq!(latest(logs.path(), kind), Some(second.clone()));
    // keep = 2: the first one goes.
    let (_, third) = create(logs.path(), kind, "20261122-100001", 2).unwrap();
    assert!(!first.exists() && second.exists() && third.exists());
    assert_eq!(latest(logs.path(), kind), Some(third));

    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&second).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    let (_, exec) = create(logs.path(), RunKind::Execute("sniper"), "x-1", 1).unwrap();
    assert!(exec.starts_with(logs.path().join("exec/sniper")));
    let (_, init) = create(logs.path(), RunKind::Init("sniper"), "x-1", 1).unwrap();
    assert!(init.starts_with(logs.path().join("init/sniper")));
}

#[test]
fn age_orders_same_second_runs() {
    let mut logs = [
        PathBuf::from("20261122-100000-10.log"),
        PathBuf::from("20261122-100000-2.log"),
        PathBuf::from("20261122-100000.log"),
        PathBuf::from("20261121-235959.log"),
    ];
    logs.sort_by(|a, b| age(a).cmp(&age(b)));
    let names: Vec<_> = logs.iter().map(|p| p.to_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "20261121-235959.log",
            "20261122-100000.log",
            "20261122-100000-2.log",
            "20261122-100000-10.log"
        ]
    );
}
