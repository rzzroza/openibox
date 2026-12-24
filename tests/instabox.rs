use openibox::config::Config;
use openibox::instabox::*;
use std::cell::RefCell;
use std::time::{Duration, Instant};

struct Mock {
    responses: RefCell<Vec<CmdOutput>>,
    calls: RefCell<Vec<Vec<String>>>,
}
impl Mock {
    fn new(responses: Vec<CmdOutput>) -> Self {
        Mock {
            responses: RefCell::new(responses),
            calls: RefCell::new(Vec::new()),
        }
    }
}
impl Instabox for Mock {
    fn run(&self, key: &str, args: &[&str], _timeout: Duration) -> CmdOutput {
        let mut v = vec![format!("key={}", key)];
        v.extend(args.iter().map(|s| s.to_string()));
        self.calls.borrow_mut().push(v);
        self.responses.borrow_mut().remove(0)
    }
}

fn cfg_with_box() -> Config {
    let mut cfg = Config::new();
    cfg.slots.get_mut("acc1").unwrap().key = "ibk_aaaaaaaaaa".into();
    cfg.slots.get_mut("acc1").unwrap().box_name = "openibox-1".into();
    cfg
}

fn out(code: i32, stdout: &str, stderr: &str) -> CmdOutput {
    CmdOutput {
        code,
        stdout: stdout.into(),
        stderr: stderr.into(),
    }
}

#[test]
fn state_of_parses_json_and_errors() {
    let cfg = cfg_with_box();
    let m = Mock::new(vec![out(0, r#"{"state":"Running"}"#, "")]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "running");

    let m = Mock::new(vec![out(0, r#"{"state":"quota_hit"}"#, "")]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "limit");

    let m = Mock::new(vec![out(1, "", "sandbox not_found")]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "no box");

    let m = Mock::new(vec![out(1, "", "rate limit exceeded")]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "limit");

    let m = Mock::new(vec![out(1, "", "boom")]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "unknown");

    let m = Mock::new(vec![out(0, "not json", "")]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "unknown");
}

#[test]
fn state_of_uses_key_from_config_and_passes_box() {
    let cfg = cfg_with_box();
    let m = Mock::new(vec![out(0, r#"{"state":"running"}"#, "")]);
    let _ = state_of(&m, &cfg, "acc1");
    let calls = m.calls.borrow();
    assert_eq!(calls[0][0], "key=ibk_aaaaaaaaaa");
    assert_eq!(&calls[0][1..], &["get", "openibox-1", "--json"]);
}

#[test]
fn missing_key_returns_unknown() {
    let cfg = Config::new();
    let m = Mock::new(vec![]);
    assert_eq!(state_of(&m, &cfg, "acc1"), "unknown");
}

#[test]
fn list_boxes_parses_json_and_reports_error() {
    let m = Mock::new(vec![out(0, r#"[{"name":"openibox-1"}]"#, "")]);
    let boxes = list_boxes(&m, "ibk_x").unwrap();
    assert_eq!(boxes[0]["name"], "openibox-1");

    let m = Mock::new(vec![out(1, "", "401 unauthorized")]);
    assert!(list_boxes(&m, "ibk_x").is_err());
}

#[test]
fn run_with_timeout_kills_and_returns_124() {
    let start = Instant::now();
    let r = run_with_timeout(
        "/bin/sh",
        &["-c".to_string(), "sleep 5".to_string()],
        &[],
        Duration::from_millis(200),
    );
    assert_eq!(r.code, 124);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn run_with_timeout_passes_env_and_captures_output() {
    let r = run_with_timeout(
        "/bin/sh",
        &[
            "-c".to_string(),
            "printf %s \"$INSTABOX_API_KEY\"".to_string(),
        ],
        &[("INSTABOX_API_KEY".to_string(), "ibk_secret".to_string())],
        Duration::from_secs(5),
    );
    assert_eq!(r.code, 0);
    assert_eq!(r.stdout, "ibk_secret");
}

#[test]
fn url_of_extracts_last_https_line() {
    let cfg = cfg_with_box();
    let m = Mock::new(vec![out(
        0,
        "noise\nhttps://old.trycloudflare.com\nhttps://new.trycloudflare.com\n",
        "",
    )]);
    assert_eq!(url_of(&m, &cfg, "acc1"), "https://new.trycloudflare.com");
}
