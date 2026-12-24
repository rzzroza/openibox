use openibox::config::{Config, Mode, Paths, Slot};
use std::os::unix::fs::PermissionsExt;

fn test_paths(dir: &tempfile::TempDir) -> Paths {
    Paths::new(dir.path().join("config"), dir.path().join("state"))
}

#[test]
fn fresh_config_seeds_default_slots() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let cfg = Config::load(&paths.env_file);
    assert_eq!(cfg.slots.len(), 3);
    assert_eq!(cfg.slot_order(), vec!["acc1", "acc2", "acc3"]);
    assert_eq!(cfg.slots["acc1"].box_name, "openibox-1");
    assert!(cfg.keyed_slots().is_empty());
    assert_eq!(cfg.mode, Mode::Auto);
    assert!(!cfg.paused);
}

#[test]
fn parse_slots_order_and_find_slot() {
    let dir = tempfile::tempdir().unwrap();
    let env = dir.path().join("ibox.env");
    std::fs::write(
        &env,
        "# comment\nACTIVE=acc1\nMODE=auto\nCUSTOM_URL=\n\
         ACC1_BOX=openibox-1\nACC1_ACCOUNT=one@example.com\nACC1_KEY=ibk_aaaaaaaaaa\n\
         ACC2_BOX=openibox-2\nACC2_ACCOUNT=two@example.com\nACC2_KEY=\n\
         ACC3_BOX=openibox-3\nACC3_ACCOUNT=\nACC3_KEY=\n\
         Z9_BOX=box-z\nZ9_ACCOUNT=zed@example.com\nZ9_KEY=ibk_zzzzzzzzzz\n\
         A0_BOX=box-a\nA0_ACCOUNT=alpha@example.com\nA0_KEY=ibk_0000000000\n",
    )
    .unwrap();
    let cfg = Config::load(&env);
    assert_eq!(cfg.slot_order(), vec!["acc1", "acc2", "acc3", "a0", "z9"]);
    assert_eq!(cfg.keyed_slots(), vec!["acc1", "a0", "z9"]);
    assert_eq!(cfg.find_slot("acc2").as_deref(), Some("acc2"));
    assert_eq!(cfg.find_slot("two@example.com").as_deref(), Some("acc2"));
    assert_eq!(cfg.find_slot("box-z").as_deref(), Some("z9"));
    assert_eq!(cfg.find_slot("ZED@").as_deref(), Some("z9"));
    assert_eq!(cfg.find_slot("nope"), None);
}

#[test]
fn save_roundtrip_is_atomic_and_0600_with_backup() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let mut cfg = Config::load(&paths.env_file);
    cfg.slots.get_mut("acc1").unwrap().key = "ibk_1111111111".into();
    cfg.slots.get_mut("acc1").unwrap().account = "one@example.com".into();
    cfg.active = "acc1".into();
    cfg.mode = Mode::Custom;
    cfg.custom_url = "https://example.com".into();
    cfg.save(&paths).unwrap();

    let mode = std::fs::metadata(&paths.env_file)
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    let old = std::fs::read_to_string(&paths.env_file).unwrap();
    let cfg2 = Config::load(&paths.env_file);
    assert_eq!(cfg2.slots["acc1"].key, "ibk_1111111111");
    assert_eq!(cfg2.mode, Mode::Custom);
    assert_eq!(cfg2.active, "acc1");

    // second save creates backup of previous content with 0600
    let mut cfg3 = cfg2.clone();
    cfg3.active = "acc2".into();
    cfg3.save(&paths).unwrap();
    let bak = paths.config_dir.join("ibox.env.bak");
    assert_eq!(std::fs::read_to_string(&bak).unwrap(), old);
    let bmode = std::fs::metadata(&bak).unwrap().permissions().mode() & 0o777;
    assert_eq!(bmode, 0o600);
    assert_eq!(Config::load(&paths.env_file).active, "acc2");
    // no temp files left behind
    let leftovers: Vec<_> = std::fs::read_dir(&paths.config_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.contains(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "leftovers: {:?}", leftovers);
}

#[test]
fn next_free_slot_never_overwrites_keyed_slots() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let mut cfg = Config::load(&paths.env_file);
    assert_eq!(cfg.next_free_slot(), "acc1");
    cfg.slots.get_mut("acc1").unwrap().key = "ibk_1111111111".into();
    assert_eq!(cfg.next_free_slot(), "acc2");
    cfg.slots.get_mut("acc2").unwrap().key = "ibk_2222222222".into();
    cfg.slots.get_mut("acc3").unwrap().key = "ibk_3333333333".into();
    assert_eq!(cfg.next_free_slot(), "acc4");
    cfg.slots.insert(
        "acc4".into(),
        Slot {
            box_name: "openibox-4".into(),
            account: String::new(),
            key: "ibk_4444444444".into(),
        },
    );
    assert_eq!(cfg.next_free_slot(), "acc5");
}

#[test]
fn paths_use_config_and_state_dirs() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    assert_eq!(paths.env_file, dir.path().join("config/ibox.env"));
    assert_eq!(
        paths.backup_file,
        dir.path().join("config/9router-backup.tgz")
    );
    assert_eq!(paths.lock_file, dir.path().join("state/openibox.lock"));
    assert_eq!(paths.guard_state, dir.path().join("state/guard-state.json"));
    assert_eq!(paths.guard_log, dir.path().join("state/guard.log"));
}
