mod common;
use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn config_one_key() -> &'static str {
    "ACTIVE=acc1\nMODE=auto\nCUSTOM_URL=\nACC1_BOX=openibox-1\nACC1_ACCOUNT=one@example.com\nACC1_KEY=ibk_1111111111\nACC2_BOX=openibox-2\nACC2_ACCOUNT=\nACC2_KEY=\nACC3_BOX=openibox-3\nACC3_ACCOUNT=\nACC3_KEY=\n"
}

#[test]
fn usage_and_validation_exit_codes() {
    let env = TestEnv::new();
    let o = env.cmd(&["unknowncmd"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stdout(&o).contains("unknown command"));

    let o = env.cmd(&["key"]);
    assert_eq!(o.status.code(), Some(2));

    let o = env.cmd(&["remove"]);
    assert_eq!(o.status.code(), Some(2));

    for bad in ["abc123", "ibk_ab", "ibk_abc def"] {
        let o = env.cmd(&["key", bad]);
        assert_eq!(o.status.code(), Some(1), "key={} out={}", bad, stdout(&o));
    }
    let o = env.cmd(&["--version"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        stdout(&o).trim(),
        format!("openibox v{}", env!("CARGO_PKG_VERSION"))
    );
    let o = env.cmd(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains("uninstall --yes"));
}

#[test]
fn remove_missing_account_exits_one() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    let o = env.cmd(&["remove", "nope@example.com"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("account not found"));
}

#[test]
fn on_unknown_box_and_unhealthy_tunnel_exit_one() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    let o = env.cmd(&["on", "bogus"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("unknown box"));

    env.set_state("openibox-1", "running");
    env.opencode_json(r#"{"provider":{"9router":{"options":{"baseURL":"https://old/v1"}}}}"#);
    let o = env.cmd(&["on"]);
    assert_eq!(o.status.code(), Some(1), "out={}", stdout(&o));
    let s = stdout(&o);
    assert!(!s.contains("9router connected"), "false connected: {}", s);
    assert!(!s.contains("online"));
    assert!(s.contains("not ready"));
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("ACTIVE=acc1"));
}

#[test]
fn doctor_standby_is_ok_and_limit_fails() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    env.opencode_json(r#"{"provider":{"9router":{"options":{"baseURL":"https://x/v1"}}}}"#);
    env.set_state("openibox-1", "paused");
    let o = env.cmd(&["doctor"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let s = stdout(&o);
    assert!(s.contains("pause"), "{}", s);
    assert!(!s.lines().any(|l| l.contains("pause") && l.contains('✗')));

    env.set_state("openibox-1", "limit");
    let o = env.cmd(&["doctor"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("LIMIT"));
}

#[test]
fn status_narrow_terminal_does_not_crash_and_truncates() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    env.set_state("openibox-1", "paused");
    let o = env.cmd_env(&["status"], &[("COLUMNS", "25")]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    assert!(stdout(&o).contains('…'));
}

#[test]
fn connect_validates_url_and_updates_opencode() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    let oc = env.opencode_json(
        r#"{"provider":{"9router":{"options":{"baseURL":"https://old/v1"}}},"theme":"dark"}"#,
    );
    let o = env.cmd(&["connect", "invalid url"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("invalid URL"));

    let o = env.cmd(&["connect", "https://new.example.com"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&oc).unwrap()).unwrap();
    assert_eq!(
        v["provider"]["9router"]["options"]["baseURL"],
        "https://new.example.com/v1"
    );
    assert_eq!(v["theme"], "dark");
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("MODE=custom"));
    assert!(saved.contains("CUSTOM_URL=https://new.example.com"));

    let o = env.cmd(&["connect", "auto"]);
    assert_eq!(o.status.code(), Some(0));
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("MODE=auto"));
}

#[test]
fn restore_accepts_account_email() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    fs::write(env.config.join("9router-backup.tgz"), b"abc").unwrap();
    let o = env.cmd(&["restore", "one@example.com"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let s = stdout(&o);
    assert!(s.contains("restore to"));
    assert!(s.contains("one@example.com"));
    assert!(s.contains("config restored"));

    let o = env.cmd(&["restore", "nobody@example.com"]);
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn backup_writes_0600_file() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    fs::write(env.fake.join("backup_b64"), "aGVsbG8=").unwrap();
    let o = env.cmd(&["backup"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let p = env.config.join("9router-backup.tgz");
    assert_eq!(fs::read(&p).unwrap(), b"hello");
    let mode = fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn key_adds_new_slot_when_all_slots_keyed() {
    let env = TestEnv::new();
    env.write_config(
        "ACTIVE=acc1\nMODE=auto\nCUSTOM_URL=\n\
         ACC1_BOX=openibox-1\nACC1_ACCOUNT=a@e.com\nACC1_KEY=ibk_1111111111\n\
         ACC2_BOX=openibox-2\nACC2_ACCOUNT=b@e.com\nACC2_KEY=ibk_2222222222\n\
         ACC3_BOX=openibox-3\nACC3_ACCOUNT=c@e.com\nACC3_KEY=ibk_3333333333\n",
    );
    env.opencode_json(r#"{"provider":{"9router":{"options":{"baseURL":"https://old/v1"}}}}"#);
    fs::write(env.fake.join("list.json"), r#"[{"name":"openibox-9"}]"#).unwrap();
    env.set_state("openibox-9", "running");
    let o = env.cmd(&["key", "ibk_9999999999"]);
    // tunnel not ready -> exit 1, but key must be saved in new slot without overwriting acc1
    assert_eq!(o.status.code(), Some(1), "out={}", stdout(&o));
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("ACC1_KEY=ibk_1111111111"), "{}", saved);
    assert!(saved.contains("ACC4_KEY=ibk_9999999999"), "{}", saved);
    assert!(saved.contains("ACC4_BOX=openibox-9"), "{}", saved);
}

#[test]
fn guard_unknown_logs_once_and_exits_zero() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    env.set_state("openibox-1", "unknown");
    let o1 = env.cmd(&["guard"]);
    assert_eq!(o1.status.code(), Some(0));
    assert!(stdout(&o1).contains("state unknown"));
    let o2 = env.cmd(&["guard"]);
    assert_eq!(o2.status.code(), Some(0));
    assert!(stdout(&o2).trim().is_empty(), "second out={}", stdout(&o2));
}

#[test]
fn uninstall_removes_persistence_and_purge_removes_config() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    let bin = env.dir.path().join("fakebin");
    fs::create_dir_all(&bin).unwrap();
    for name in ["openibox", "openibox-guard-loop"] {
        let p = bin.join(name);
        fs::write(&p, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let rc = env.home.join(".bashrc");
    fs::write(
        &rc,
        "export A=1\n\n# openibox guard persistence\nif command -v openibox >/dev/null 2>&1; then\n  pgrep -f 'openibox-guard-loop' >/dev/null 2>&1 || openibox-guard-loop &\nfi\nexport B=2\n",
    )
    .unwrap();
    fs::write(
        env.fake.join("crontab.txt"),
        "0 1 * * * echo hi\n@reboot /x/openibox guard >> /tmp/l 2>&1\n",
    )
    .unwrap();
    fs::write(env.state.join("guard.log"), "log").unwrap();
    let bin_dirs = bin.to_string_lossy().to_string();

    let o = env.cmd_env(&["uninstall"], &[("OPENIBOX_BIN_DIRS", &bin_dirs)]);
    assert_eq!(o.status.code(), Some(0));
    assert!(exists(&bin.join("openibox")));
    assert!(stdout(&o).contains("will remove"));

    let o = env.cmd_env(&["uninstall", "--yes"], &[("OPENIBOX_BIN_DIRS", &bin_dirs)]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    assert!(!exists(&bin.join("openibox")));
    assert!(!exists(&bin.join("openibox-guard-loop")));
    let rc_after = fs::read_to_string(&rc).unwrap();
    assert!(rc_after.contains("export A=1"));
    assert!(rc_after.contains("export B=2"));
    assert!(!rc_after.contains("openibox-guard-loop"));
    assert!(!env.state.exists());
    assert!(env.config.join("ibox.env").exists());
    let cron_after = fs::read_to_string(env.fake.join("crontab.txt")).unwrap();
    assert!(!cron_after.contains("openibox-guard"));
    assert!(cron_after.contains("echo hi"));

    let o = env.cmd_env(
        &["uninstall", "--yes", "--purge"],
        &[("OPENIBOX_BIN_DIRS", &bin_dirs)],
    );
    assert_eq!(o.status.code(), Some(0));
    assert!(!env.config.exists());
}

#[test]
fn shell_runs_commands_and_exits() {
    let env = TestEnv::new();
    let o = env.cmd(&["shell"]);
    // no stdin => immediate EOF, exits cleanly
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn on_healthy_tunnel_but_missing_opencode_provider_fails_loudly() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for _ in 0..30 {
            let Ok((mut s, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 1024];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let body = if req.contains("/v1/models") {
                r#"{"data":[]}"#
            } else {
                "ok"
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    let env = TestEnv::new();
    env.write_config(config_one_key());
    env.set_state("openibox-1", "running");
    env.set_url(&format!("http://{}", addr));
    // no opencode config at all -> connect_url must fail
    let o = env.cmd(&["on"]);
    assert_eq!(o.status.code(), Some(1), "out={}", stdout(&o));
    let s = stdout(&o);
    assert!(s.contains("failed to update opencode config"), "{}", s);
    assert!(!s.contains("9router connected"), "{}", s);
}

#[test]
fn enable_adds_profile_hook_and_cron_without_spawning_guard() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    fs::write(env.home.join(".bashrc"), "export A=1\n").unwrap();
    let bin_dirs = env.bin.to_string_lossy().to_string();
    let o = env.cmd_env(&["enable"], &[("OPENIBOX_BIN_DIRS", &bin_dirs)]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let s = stdout(&o);
    assert!(s.contains("shell profile hook added"), "{}", s);
    assert!(s.contains("cron @reboot entry added"), "{}", s);
    let rc = fs::read_to_string(env.home.join(".bashrc")).unwrap();
    assert!(rc.contains("# openibox guard persistence"));
    let cron = fs::read_to_string(env.fake.join("crontab.txt")).unwrap();
    assert!(cron.contains("openibox") && cron.contains("guard"));
    assert!(env.bin.join("openibox-guard-loop").exists());
    // second run is idempotent
    let o2 = env.cmd_env(&["enable"], &[("OPENIBOX_BIN_DIRS", &bin_dirs)]);
    assert_eq!(o2.status.code(), Some(0));
    let s2 = stdout(&o2);
    assert!(s2.contains("already present"), "{}", s2);
}

#[test]
fn status_shows_clear_labels_for_all_accounts() {
    let env = TestEnv::new();
    env.write_config(
        "ACTIVE=acc1\nMODE=auto\nCUSTOM_URL=\nPAUSED=0\n\
         ACC1_BOX=openibox-1\nACC1_ACCOUNT=alpha@e.com\nACC1_KEY=ibk_1111111111\n\
         ACC2_BOX=openibox-2\nACC2_ACCOUNT=beta@e.com\nACC2_KEY=ibk_2222222222\n\
         ACC3_BOX=openibox-3\nACC3_ACCOUNT=gamma@e.com\nACC3_KEY=ibk_3333333333\n",
    );
    env.set_state("openibox-1", "running");
    env.set_state("openibox-2", "paused");
    env.set_state("openibox-3", "limit");
    let o = env.cmd(&["status"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let s = stdout(&o);
    let line = |who: &str| {
        s.lines()
            .find(|l| l.contains(who))
            .unwrap_or("")
            .to_string()
    };
    assert!(
        line("alpha@e.com").split_whitespace().any(|w| w == "on"),
        "{}",
        s
    );
    assert!(
        line("beta@e.com").split_whitespace().any(|w| w == "pause"),
        "{}",
        s
    );
    assert!(
        line("gamma@e.com").split_whitespace().any(|w| w == "limit"),
        "{}",
        s
    );
}

#[test]
fn manual_off_pauses_guard_and_status_shows_off() {
    let env = TestEnv::new();
    env.write_config(config_one_key());
    env.opencode_json(r#"{"provider":{"9router":{"options":{"baseURL":"https://x/v1"}}}}"#);
    env.set_state("openibox-1", "running");

    let o = env.cmd(&["off"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("PAUSED=1"), "{}", saved);

    let o = env.cmd(&["status"]);
    let s = stdout(&o);
    let line = s
        .lines()
        .find(|l| l.contains("one@example.com"))
        .unwrap_or("");
    assert!(line.split_whitespace().any(|w| w == "off"), "{}", s);

    let o = env.cmd(&["guard"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    assert!(stdout(&o).contains("manual pause"), "{}", stdout(&o));
    let cmds = fs::read_to_string(env.fake.join("cmd.log")).unwrap_or_default();
    assert!(
        !cmds.contains("resume"),
        "guard resumed while manual off: {}",
        cmds
    );

    // `on` clears manual off even if tunnel is not ready yet
    let o = env.cmd(&["on"]);
    assert_eq!(o.status.code(), Some(1));
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("PAUSED=0"), "{}", saved);
}

#[test]
fn guard_failover_on_limit_moves_active_to_next_account() {
    let env = TestEnv::new();
    env.write_config(
        "ACTIVE=acc1\nMODE=auto\nCUSTOM_URL=\nPAUSED=0\n\
         ACC1_BOX=openibox-1\nACC1_ACCOUNT=a@e.com\nACC1_KEY=ibk_1111111111\n\
         ACC2_BOX=openibox-2\nACC2_ACCOUNT=b@e.com\nACC2_KEY=ibk_2222222222\n\
         ACC3_BOX=openibox-3\nACC3_ACCOUNT=\nACC3_KEY=\n",
    );
    env.opencode_json(r#"{"provider":{"9router":{"options":{"baseURL":"https://old/v1"}}}}"#);
    env.set_state("openibox-1", "limit");
    env.set_state("openibox-2", "running");
    let o = env.cmd(&["guard"]);
    let s = stdout(&o);
    assert!(s.contains("auto-switch"), "{}", s);
    let saved = fs::read_to_string(env.config.join("ibox.env")).unwrap();
    assert!(saved.contains("ACTIVE=acc2"), "{}", saved);
}

#[test]
fn status_shows_limit_when_upstream_returns_429() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for _ in 0..20 {
            let Ok((mut s, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 1024];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let (status, body) = if req.contains("/v1/models") {
                (429, "rate limit exceeded")
            } else {
                (200, "ok")
            };
            let resp = format!(
                "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status,
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    let env = TestEnv::new();
    env.write_config(config_one_key());
    env.set_state("openibox-1", "running");
    env.set_url(&format!("http://{}", addr));
    let o = env.cmd(&["status"]);
    assert_eq!(o.status.code(), Some(0), "out={}", stdout(&o));
    let s = stdout(&o);
    let line = s
        .lines()
        .find(|l| l.contains("one@example.com"))
        .unwrap_or("");
    assert!(line.split_whitespace().any(|w| w == "limit"), "{}", s);
}

#[test]
fn repair_without_active_account_exits_one() {
    let env = TestEnv::new();
    env.write_config(
        "ACTIVE=\nMODE=auto\nCUSTOM_URL=\nACC1_BOX=openibox-1\nACC1_ACCOUNT=\nACC1_KEY=\nACC2_BOX=openibox-2\nACC2_ACCOUNT=\nACC2_KEY=\nACC3_BOX=openibox-3\nACC3_ACCOUNT=\nACC3_KEY=\n",
    );
    let o = env.cmd(&["repair"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("no active account"));
}
