use openibox::accounts::{AccountCheck, DoctorLevel};
use openibox::commands::key::select_slot_for_key;
use openibox::commands::uninstall::{strip_cron_line, strip_profile_hook, uninstall_targets};
use openibox::config::Config;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

fn account_check(plain: &str, colored: &str, running: bool, healthy: bool) -> AccountCheck {
    AccountCheck {
        slot: "acc1".into(),
        acc: "a".into(),
        box_name: "b".into(),
        mark: String::new(),
        dot: String::new(),
        state_plain: plain.into(),
        state_colored: colored.into(),
        url: String::new(),
        healthy,
        running,
    }
}

#[test]
fn doctor_classification_uses_plain_state_not_colored() {
    let standby = account_check("pause", "\x1b[1;37mpause\x1b[0m", false, false);
    assert_eq!(
        openibox::accounts::classify_account(&standby),
        DoctorLevel::Info
    );
    let off = account_check("off", "\x1b[1;37moff\x1b[0m", false, false);
    assert_eq!(
        openibox::accounts::classify_account(&off),
        DoctorLevel::Info
    );
    let limit = account_check("limit", "\x1b[31mlimit\x1b[0m", true, false);
    assert_eq!(
        openibox::accounts::classify_account(&limit),
        DoctorLevel::Bad
    );
    let healthy = account_check("on", "\x1b[32mon\x1b[0m", true, true);
    assert_eq!(
        openibox::accounts::classify_account(&healthy),
        DoctorLevel::Ok
    );
    let nokey = account_check("no key", "\x1b[31mno key\x1b[0m", false, false);
    assert_eq!(
        openibox::accounts::classify_account(&nokey),
        DoctorLevel::Info
    );
}

#[test]
fn key_selection_never_overwrites_keyed_slots() {
    let mut cfg = Config::new();
    for (i, id) in ["acc1", "acc2", "acc3"].iter().enumerate() {
        let s = cfg.slots.get_mut(*id).unwrap();
        s.key = format!("ibk_{}000000000", i + 1);
        s.account = format!("{}@example.com", i + 1);
    }
    let before = cfg.clone();
    let sel = select_slot_for_key(&cfg, &[json!({"name": "openibox-9"})]);
    assert_eq!(sel.slot, "acc4");
    assert_eq!(sel.box_name, "openibox-9");
    assert!(!sel.create_box);
    assert_eq!(cfg, before, "select must not mutate existing config");

    let sel2 = select_slot_for_key(&cfg, &[]);
    assert_eq!(sel2.slot, "acc4");
    assert_eq!(sel2.box_name, "openibox-4");
    assert!(sel2.create_box);

    let mut cfg2 = Config::new();
    cfg2.slots.get_mut("acc1").unwrap().key = "ibk_1111111111".into();
    let sel3 = select_slot_for_key(&cfg2, &[]);
    assert_eq!(sel3.slot, "acc2");
    assert_eq!(sel3.box_name, "openibox-2");
    assert!(sel3.create_box);
}

#[test]
fn guard_log_rotation_moves_large_file() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("guard.log");
    std::fs::write(&log, b"small").unwrap();
    assert!(!openibox::guard::rotate_log_if_needed(&log, 100));
    assert!(log.exists());
    std::fs::write(&log, vec![b'x'; 200]).unwrap();
    assert!(openibox::guard::rotate_log_if_needed(&log, 100));
    assert!(!log.exists());
    assert!(dir.path().join("guard.log.1").exists());
}

#[test]
fn config_preserves_unknown_keys_and_version() {
    let dir = tempfile::tempdir().unwrap();
    let env = dir.path().join("ibox.env");
    std::fs::write(
        &env,
        "CONFIG_VERSION=1\nACTIVE=acc1\nMODE=auto\nCUSTOM_URL=\nCUSTOM_NOTE=hello=world\n\
         ACC1_BOX=openibox-1\nACC1_ACCOUNT=\nACC1_KEY=\n",
    )
    .unwrap();
    let mut cfg = Config::load(&env);
    assert_eq!(cfg.version, 1);
    assert_eq!(
        cfg.extra.get("CUSTOM_NOTE").map(|s| s.as_str()),
        Some("hello=world")
    );
    cfg.extra.insert("ANOTHER".into(), "value".into());
    let paths = openibox::config::Paths::new(dir.path().join("cfg"), dir.path().join("state"));
    cfg.save(&paths).unwrap();
    let text = std::fs::read_to_string(&paths.env_file).unwrap();
    assert!(text.contains("CONFIG_VERSION=1"));
    assert!(text.contains("CUSTOM_NOTE=hello=world"));
    assert!(text.contains("ANOTHER=value"));
    let cfg2 = Config::load(&paths.env_file);
    assert_eq!(cfg2.extra.get("ANOTHER").map(|s| s.as_str()), Some("value"));
}

#[test]
fn profile_hook_and_cron_stripping() {
    let content = "export A=1\n\n# openibox guard persistence\nif command -v openibox >/dev/null 2>&1; then\n  pgrep -f 'openibox-guard-loop' >/dev/null 2>&1 || openibox-guard-loop &\nfi\nexport B=2\n";
    let (out, changed) = strip_profile_hook(content);
    assert!(changed);
    assert!(out.contains("export A=1"));
    assert!(out.contains("export B=2"));
    assert!(!out.contains("openibox guard persistence"));
    assert!(!out.contains("openibox-guard-loop"));
    let (out2, changed2) = strip_profile_hook(&out);
    assert!(!changed2);
    assert_eq!(out2, out);

    let cron =
        "0 1 * * * echo hi\n@reboot /usr/bin/openibox guard >> /tmp/log 2>&1\n@reboot other\n";
    let (c, ch) = strip_cron_line(cron);
    assert!(ch);
    assert!(c.contains("echo hi"));
    assert!(c.contains("@reboot other"));
    assert!(!c.contains("openibox-guard"));
}

#[test]
fn uninstall_targets_only_lists_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("openibox"), "x").unwrap();
    std::fs::set_permissions(bin.join("openibox"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let targets = uninstall_targets(dir.path(), std::slice::from_ref(&bin));
    assert_eq!(targets, vec![bin.join("openibox")]);
}
