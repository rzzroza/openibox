use crate::app::{env_ms, env_usize, sleep_ms, App};
use crate::fsutil::atomic_write;
use crate::instabox::state_of;
use crate::opencode;
use crate::ui;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn validate_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("invalid URL".to_string());
    }
    if raw.chars().any(|c| c.is_whitespace()) || raw.len() > 2048 {
        return Err("invalid URL".to_string());
    }
    let with_scheme = if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{}", raw)
    };
    let parsed = url::Url::parse(&with_scheme).map_err(|_| "invalid URL".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().unwrap_or("").is_empty() {
        return Err("invalid URL".to_string());
    }
    Ok(with_scheme)
}

pub fn normalize_base(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        trimmed.to_string()
    } else {
        format!("{}/v1", trimmed)
    }
}

pub fn connect_url(app: &App, url: &str, quiet: bool) -> i32 {
    let base = normalize_base(url);
    match opencode::set_base_url(&app.oc_paths, &base) {
        Ok(res) => {
            if !quiet {
                for p in &res.updated {
                    println!("  {} updated {}", ui::green("✓", app.tty), p.display());
                }
                println!(
                    "  {} {}",
                    ui::dim("baseURL set to:", app.tty),
                    ui::bold(&base, app.tty)
                );
                println!(
                    "  {}",
                    ui::dim("restart opencode to apply changes", app.tty)
                );
            }
            0
        }
        Err(e) => {
            if !quiet {
                println!("  {} {}", ui::red("error:", app.tty), e);
            }
            1
        }
    }
}

pub fn guard_running() -> bool {
    let Ok(out) = Command::new("pgrep")
        .args(["-af", "openibox-guard-loop"])
        .output()
    else {
        return false;
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|l| !l.trim().is_empty() && !l.contains("pgrep"))
}

pub fn guard_loop_path(app: &App) -> PathBuf {
    if let Ok(v) = std::env::var("OPENIBOX_BIN_DIRS") {
        if let Some(first) = std::env::split_paths(&v).next() {
            return first.join("openibox-guard-loop");
        }
    }
    if can_write_dir(std::path::Path::new("/usr/local/bin")) {
        PathBuf::from("/usr/local/bin/openibox-guard-loop")
    } else {
        app.home.join(".local/bin/openibox-guard-loop")
    }
}

fn can_write_dir(dir: &std::path::Path) -> bool {
    let probe = dir.join(format!(".openibox-probe-{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn write_guard_loop(app: &App) -> Option<PathBuf> {
    let log = app.paths.guard_log.to_string_lossy().to_string();
    let _ = fs::create_dir_all(&app.paths.state_dir);
    let cmd = format!(
        "#!/usr/bin/env bash\nwhile true; do {} guard >> {} 2>&1; sleep 120; done\n",
        sh_quote(&app.exe.to_string_lossy()),
        sh_quote(&log)
    );
    let mut candidates = vec![guard_loop_path(app)];
    candidates.push(app.home.join(".local/bin/openibox-guard-loop"));
    candidates.dedup();
    candidates
        .into_iter()
        .find(|path| atomic_write(path, cmd.as_bytes(), 0o755).is_ok())
}

pub fn ensure_guard(app: &App) {
    if guard_running() {
        return;
    }
    let Some(loop_path) = write_guard_loop(app) else {
        return;
    };
    let mut cmd = Command::new(&loop_path);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.process_group(0);
    if cmd.spawn().is_ok() && !app.quiet {
        println!(
            "  {} auto-guard on (checks every 2 min)",
            ui::green("✓", app.tty)
        );
    }
}

pub fn enforce_single(app: &App, keep: &str) {
    let active = if keep.is_empty() {
        app.cfg.active.as_str()
    } else {
        keep
    };
    for slot in app.cfg.slot_order() {
        if slot == active {
            continue;
        }
        let Some(s) = app.cfg.slots.get(&slot) else {
            continue;
        };
        if s.key.is_empty() {
            continue;
        }
        if state_of(app.ib.as_ref(), &app.cfg, &slot) == "running" {
            let _ = app
                .ib
                .run(&s.key, &["suspend", &s.box_name], Duration::from_secs(60));
            let acc = if s.account.is_empty() {
                slot.clone()
            } else {
                s.account.clone()
            };
            println!(
                "  {} {} {}",
                ui::dim("standby:", app.tty),
                ui::bold(&acc, app.tty),
                ui::dim("(suspended)", app.tty)
            );
        }
    }
}

pub fn refresh_tunnel(app: &App, slot: &str, quiet: bool) -> String {
    let Some(s) = app.cfg.slots.get(slot) else {
        return String::new();
    };
    if s.box_name.is_empty() {
        return String::new();
    }
    if !quiet {
        println!("  {}", ui::dim("refreshing tunnel...", app.tty));
    }
    let fix = "systemctl --user start 9router.service 2>/dev/null || true; \
               systemctl --user restart cloudflared.service 2>/dev/null || \
               systemctl --user start cloudflared.service 2>/dev/null || true; sleep 10";
    let _ = app.ib.run(
        &s.key,
        &["exec", &s.box_name, "--", fix],
        Duration::from_secs(90),
    );
    let attempts = env_usize("OPENIBOX_POLL_ATTEMPTS", 20);
    let interval = env_ms("OPENIBOX_POLL_MS", 3000);
    for _ in 0..attempts {
        let url = crate::instabox::url_of(app.ib.as_ref(), &app.cfg, slot);
        if !url.is_empty() && app.health.is_fully_healthy(&url) {
            return url;
        }
        sleep_ms(interval);
    }
    String::new()
}

pub fn bootstrap_script() -> String {
    let port = std::env::var("OPENIBOX_ROUTER_PORT").unwrap_or_else(|_| "20128".to_string());
    let script = r#"command -v 9router >/dev/null || npm install -g 9router; \
if ! command -v cloudflared >/dev/null; then ARCH=$(uname -m); case "$ARCH" in aarch64|arm64) CF=arm64;; *) CF=amd64;; esac; \
curl -fsSL -o /tmp/cloudflared "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-$CF" && sudo install -m755 /tmp/cloudflared /usr/local/bin/cloudflared; fi; \
mkdir -p /data/home/.config/systemd/user; \
ROUTER_BIN=$(command -v 9router || echo /opt/npm/bin/9router); \
if [ ! -f /data/home/.config/systemd/user/9router.service ]; then printf '%s\n' '[Unit]' 'Description=9Router AI gateway' 'After=network-online.target' '' '[Service]' "ExecStart=$ROUTER_BIN -n --skip-update" 'Restart=always' 'RestartSec=5' '' '[Install]' 'WantedBy=default.target' > /data/home/.config/systemd/user/9router.service; fi; \
if [ ! -f /data/home/.config/systemd/user/cloudflared.service ]; then printf '%s\n' '[Unit]' 'Description=Cloudflare tunnel for 9router' 'After=network-online.target 9router.service' '' '[Service]' 'ExecStart=/usr/local/bin/cloudflared tunnel --url http://localhost:__PORT__ --no-autoupdate' 'Restart=always' 'RestartSec=5' '' '[Install]' 'WantedBy=default.target' > /data/home/.config/systemd/user/cloudflared.service; fi; \
systemctl --user daemon-reload; \
systemctl --user enable --now cloudflared.service 2>/dev/null; \
systemctl --user start 9router 2>/dev/null || true; \
sleep 8"#;
    script.replace("__PORT__", &port)
}
