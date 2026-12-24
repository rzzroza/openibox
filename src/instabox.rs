use crate::config::Config;
use serde_json::Value;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const LIMIT_WORDS: &[&str] = &[
    "limit",
    "quota",
    "cooldown",
    "max run",
    "max_run",
    "exceeded",
    "unavailable",
    "suspended_limit",
];

#[derive(Debug, Clone, Default)]
pub struct CmdOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl CmdOutput {
    pub fn combined_lower(&self) -> String {
        format!("{}{}", self.stdout, self.stderr).to_ascii_lowercase()
    }
}

pub trait Instabox {
    fn run(&self, key: &str, args: &[&str], timeout: Duration) -> CmdOutput;
}

pub struct ProcessInstabox;

impl Instabox for ProcessInstabox {
    fn run(&self, key: &str, args: &[&str], timeout: Duration) -> CmdOutput {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let env = vec![("INSTABOX_API_KEY".to_string(), key.to_string())];
        run_with_timeout("instabox", &owned, &env, timeout)
    }
}

pub fn run_with_timeout(
    program: &str,
    args: &[String],
    env: &[(String, String)],
    timeout: Duration,
) -> CmdOutput {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.process_group(0);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return CmdOutput {
                code: 1,
                stdout: String::new(),
                stderr: e.to_string(),
            }
        }
    };
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = stdout_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = stderr_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let pid = child.id() as i32;
                    unsafe {
                        libc::kill(-pid, libc::SIGKILL);
                    }
                    let _ = child.kill();
                    timed_out = true;
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                break child.wait().ok();
            }
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    let code = if timed_out {
        124
    } else {
        status.and_then(|s| s.code()).unwrap_or(1)
    };
    CmdOutput {
        code,
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: String::from_utf8_lossy(&stderr).to_string(),
    }
}

pub fn state_of(ib: &dyn Instabox, cfg: &Config, slot: &str) -> String {
    let Some(s) = cfg.slots.get(slot) else {
        return "unknown".to_string();
    };
    if s.key.is_empty() {
        return "unknown".to_string();
    }
    let box_name = s.box_name.as_str();
    let out = ib.run(
        &s.key,
        &["get", box_name, "--json"],
        Duration::from_secs(60),
    );
    if out.code != 0 {
        let blob = out.combined_lower();
        if blob.contains("not_found") || blob.contains("no sandbox") {
            return "no box".to_string();
        }
        if LIMIT_WORDS.iter().any(|w| blob.contains(w)) {
            return "limit".to_string();
        }
        return "unknown".to_string();
    }
    let Ok(v) = serde_json::from_str::<Value>(&out.stdout) else {
        return "unknown".to_string();
    };
    let state = v
        .get("state")
        .and_then(|x| x.as_str())
        .unwrap_or("unknown")
        .to_ascii_lowercase();
    if state.contains("limit") || state.contains("quota") || state.contains("cooldown") {
        "limit".to_string()
    } else if state.is_empty() {
        "unknown".to_string()
    } else {
        state
    }
}

pub fn list_boxes(ib: &dyn Instabox, token: &str) -> Result<Vec<Value>, String> {
    let out = ib.run(token, &["list", "--json"], Duration::from_secs(60));
    if out.code != 0 {
        let msg = if !out.stderr.trim().is_empty() {
            out.stderr.trim().to_string()
        } else if !out.stdout.trim().is_empty() {
            out.stdout.trim().to_string()
        } else {
            "instabox list failed".to_string()
        };
        return Err(msg);
    }
    match serde_json::from_str::<Value>(&out.stdout) {
        Ok(Value::Array(items)) => Ok(items),
        Ok(_) => Ok(Vec::new()),
        Err(_) => Ok(Vec::new()),
    }
}

pub fn ensure_box(ib: &dyn Instabox, token: &str, name: &str) -> Result<(), String> {
    let out = ib.run(token, &["create", "--name", name], Duration::from_secs(300));
    let msg = format!("{}\n{}", out.stdout, out.stderr).trim().to_string();
    if out.code != 0 && (msg.contains("401") || msg.to_ascii_lowercase().contains("unauthorized")) {
        return Err("invalid API key (401 Unauthorized)".to_string());
    }
    if out.code == 0 {
        Ok(())
    } else {
        Err(msg)
    }
}

pub fn url_of(ib: &dyn Instabox, cfg: &Config, slot: &str) -> String {
    let Some(s) = cfg.slots.get(slot) else {
        return String::new();
    };
    if s.key.is_empty() {
        return String::new();
    }
    let cmd = "grep -o 'https://[a-z0-9-]*\\.trycloudflare\\.com' /tmp/cf.log 2>/dev/null | tail -1; journalctl --user -u cloudflared --no-pager 2>/dev/null | grep -o 'https://[a-z0-9-]*\\.trycloudflare\\.com' | tail -1";
    let out = ib.run(
        &s.key,
        &["exec", &s.box_name, "--", cmd],
        Duration::from_secs(45),
    );
    for line in out.stdout.lines().rev() {
        let line = line.trim();
        if line.starts_with("https://") || line.starts_with("http://") {
            return line.to_string();
        }
    }
    String::new()
}
