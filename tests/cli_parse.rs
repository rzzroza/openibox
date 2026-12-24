use openibox::cli::*;
use openibox::lock::FileLock;
use std::time::{Duration, Instant};

#[test]
fn parses_command_args_and_quiet_flag_anywhere() {
    let p = parse_args(vec![]);
    assert_eq!(p.cmd, "status");
    assert!(!p.quiet);
    assert!(p.rest.is_empty());

    let p = parse_args(vec!["--quiet".into(), "status".into()]);
    assert!(p.quiet);
    assert_eq!(p.cmd, "status");

    let p = parse_args(vec!["key".into(), "ibk_abc".into(), "-q".into()]);
    assert!(p.quiet);
    assert_eq!(p.cmd, "key");
    assert_eq!(p.rest, vec!["ibk_abc"]);

    let p = parse_args(vec!["SWITCH".into(), "acc2".into()]);
    assert_eq!(p.cmd, "switch");
    assert_eq!(p.rest, vec!["acc2"]);
}

#[test]
fn help_lists_all_commands() {
    let help = help_text(false);
    for needle in [
        "key <token>",
        "status",
        "on",
        "off",
        "switch",
        "connect",
        "backup",
        "restore",
        "remove",
        "doctor",
        "repair",
        "enable",
        "uninstall",
        "guard",
        "shell",
    ] {
        assert!(help.contains(needle), "missing {} in help", needle);
    }
}

#[test]
fn lock_blocks_until_timeout_then_succeeds_after_release() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state/openibox.lock");
    let l1 = FileLock::acquire(&path, Duration::from_millis(100)).unwrap();
    let start = Instant::now();
    let err = FileLock::acquire(&path, Duration::from_millis(150));
    assert!(err.is_err(), "second lock should time out");
    assert!(start.elapsed() >= Duration::from_millis(140));
    assert!(start.elapsed() < Duration::from_secs(2));
    drop(l1);
    let l2 = FileLock::acquire(&path, Duration::from_millis(500));
    assert!(l2.is_ok());
}
