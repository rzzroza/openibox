use crate::app::App;
use crate::runtime::{guard_running, sh_quote, write_guard_loop};
use crate::ui;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn run(app: &App) -> i32 {
    let tty = app.tty;
    println!();
    println!("  {}", ui::bold("openibox enable", tty));
    let w = ui::term_width().min(52);
    println!("  {}", ui::dim(&"─".repeat(w), tty));
    let mut done: Vec<String> = Vec::new();

    // 1) systemd user service, only when systemd is actually available
    if Path::new("/run/systemd/system").is_dir() {
        let dir = app.home.join(".config/systemd/user");
        let unit = dir.join("openibox-guard.service");
        let content = format!(
            "[Unit]\nDescription=openibox guard loop\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nExecStart={} guard\nRestart=always\nRestartSec=120\nEnvironment=HOME={}\n\n[Install]\nWantedBy=default.target\n",
            sh_quote(&app.exe.to_string_lossy()),
            sh_quote(&app.home.to_string_lossy())
        );
        let write_res = fs::create_dir_all(&dir).and_then(|_| fs::write(&unit, content));
        match write_res {
            Ok(_) => {
                let reload = Command::new("systemctl")
                    .args(["--user", "daemon-reload"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let enable = Command::new("systemctl")
                    .args(["--user", "enable", "--now", "openibox-guard.service"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if reload && enable {
                    println!(
                        "  {} systemd user service enabled: {}",
                        ui::green("✓", tty),
                        unit.display()
                    );
                    done.push(format!("systemd user service: {}", unit.display()));
                } else {
                    println!(
                        "  {} systemd unit written but enable failed: {}",
                        ui::red("✗", tty),
                        unit.display()
                    );
                }
            }
            Err(e) => println!("  {} systemd user service: {}", ui::red("✗", tty), e),
        }
    } else {
        println!(
            "  {} systemd not available as PID 1, skipping",
            ui::dim("·", tty)
        );
    }

    // 2) cron @reboot
    let has_crontab = Command::new("which")
        .arg("crontab")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if has_crontab {
        let _ = fs::create_dir_all(&app.paths.state_dir);
        let log = app.paths.guard_log.to_string_lossy().to_string();
        let cron_line = format!(
            "@reboot {} guard >> {} 2>&1",
            sh_quote(&app.exe.to_string_lossy()),
            sh_quote(&log)
        );
        let existing = Command::new("crontab")
            .arg("-l")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        if existing
            .lines()
            .any(crate::commands::uninstall::is_guard_cron_line)
        {
            println!("  {} cron @reboot already present", ui::dim("·", tty));
            done.push("cron @reboot (already present)".to_string());
        } else {
            let new_cron = if existing.trim().is_empty() {
                format!("{}\n", cron_line)
            } else {
                format!("{}\n{}\n", existing.trim_end(), cron_line)
            };
            let mut child = Command::new("crontab")
                .arg("-")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            let ok = if let Ok(ref mut c) = child {
                use std::io::Write;
                if let Some(mut stdin) = c.stdin.take() {
                    let _ = stdin.write_all(new_cron.as_bytes());
                }
                c.wait().map(|s| s.success()).unwrap_or(false)
            } else {
                false
            };
            if ok {
                println!("  {} cron @reboot entry added", ui::green("✓", tty));
                done.push("cron @reboot".to_string());
            } else {
                println!("  {} cron @reboot failed", ui::red("✗", tty));
            }
        }
    } else {
        println!(
            "  {} crontab not available, skipping cron",
            ui::dim("·", tty)
        );
    }

    // 3) shell profile hook
    let loop_path = write_guard_loop(app);
    for name in [".bashrc", ".profile"] {
        let profile = app.home.join(name);
        if !profile.exists() {
            continue;
        }
        let Ok(content) = fs::read_to_string(&profile) else {
            continue;
        };
        let marker = "# openibox guard persistence";
        if content.contains(marker) {
            println!(
                "  {} shell profile hook already present: {}",
                ui::dim("·", tty),
                profile.display()
            );
            done.push(format!(
                "shell profile: {} (already present)",
                profile.display()
            ));
            continue;
        }
        let loop_str = loop_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "openibox-guard-loop".to_string());
        let hook = format!(
            "\n{}\nif command -v openibox >/dev/null 2>&1; then\n  pgrep -f 'openibox-guard-loop' >/dev/null 2>&1 || {} &\nfi\n",
            marker,
            sh_quote(&loop_str)
        );
        let mode = fs::metadata(&profile)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0o644);
        let new_content = format!("{}{}", content, hook);
        match crate::fsutil::atomic_write(&profile, new_content.as_bytes(), mode) {
            Ok(_) => {
                println!(
                    "  {} shell profile hook added: {}",
                    ui::green("✓", tty),
                    profile.display()
                );
                done.push(format!("shell profile: {}", profile.display()));
            }
            Err(e) => println!(
                "  {} shell profile {}: {}",
                ui::red("✗", tty),
                profile.display(),
                e
            ),
        }
    }

    // 4) start guard now
    if !guard_running() {
        if let Some(loop_path) = write_guard_loop(app) {
            let mut cmd = Command::new(&loop_path);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            cmd.process_group(0);
            if cmd.spawn().is_ok() {
                println!("  {} guard loop started", ui::green("✓", tty));
                done.push("guard loop started".to_string());
            }
        } else {
            println!(
                "  {} guard loop script not found, run: openibox on",
                ui::red("!", tty)
            );
        }
    } else {
        println!("  {} guard loop already running", ui::dim("·", tty));
        done.push("guard loop already running".to_string());
    }

    println!("  {}", ui::dim(&"─".repeat(w), tty));
    if !done.is_empty() {
        println!("  {}", ui::dim("persistence configured:", tty));
        for d in done {
            println!("  {} {}", ui::dim("-", tty), ui::dim(&d, tty));
        }
    }
    println!(
        "  {}",
        ui::dim(
            "note: on this host, systemd/cron may not run as PID 1; shell profile hook covers login.",
            tty
        )
    );
    println!();
    0
}
