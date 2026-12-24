use crate::app::App;
use crate::fsutil::atomic_write;
use crate::ui;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn strip_profile_hook(content: &str) -> (String, bool) {
    let lines: Vec<&str> = content.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|l| l.trim() == "# openibox guard persistence")
    else {
        return (content.to_string(), false);
    };
    let mut end = start + 1;
    while end < lines.len() {
        if lines[end].trim() == "fi" {
            end += 1;
            break;
        }
        end += 1;
    }
    let mut out: Vec<&str> = Vec::new();
    out.extend_from_slice(&lines[..start]);
    if start > 0 && out.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        out.pop();
    }
    out.extend_from_slice(&lines[end..]);
    let mut result = out.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    (result, true)
}

pub fn is_guard_cron_line(line: &str) -> bool {
    line.contains("openibox-guard") || (line.contains("openibox") && line.contains(" guard"))
}

pub fn strip_cron_line(content: &str) -> (String, bool) {
    let lines: Vec<&str> = content.lines().collect();
    let kept: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !is_guard_cron_line(l))
        .collect();
    let changed = kept.len() != lines.len();
    let mut result = kept.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    (result, changed)
}

pub fn uninstall_targets(home: &Path, bin_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in bin_dirs {
        for name in ["openibox", "openibox-guard-loop"] {
            let p = dir.join(name);
            if p.exists() || p.is_symlink() {
                out.push(p);
            }
        }
    }
    let _ = home;
    out
}

pub fn run(app: &App, args: &[String]) -> i32 {
    let tty = app.tty;
    let yes = args.iter().any(|a| a == "--yes" || a == "-y");
    let purge = args.iter().any(|a| a == "--purge");
    let home = app.home.clone();
    let bin_dirs = if let Ok(v) = std::env::var("OPENIBOX_BIN_DIRS") {
        std::env::split_paths(&v).collect()
    } else {
        vec![PathBuf::from("/usr/local/bin"), home.join(".local/bin")]
    };
    let targets = uninstall_targets(&home, &bin_dirs);
    let unit = home.join(".config/systemd/user/openibox-guard.service");
    let profiles = [home.join(".bashrc"), home.join(".profile")];

    if !yes {
        println!("  {}", ui::bold("openibox uninstall", tty));
        println!("  {}", ui::dim("will remove:", tty));
        for p in &targets {
            println!("  {} {}", ui::dim("-", tty), p.display());
        }
        if unit.exists() {
            println!(
                "  {} {} {}",
                ui::dim("-", tty),
                unit.display(),
                ui::dim("(systemd unit)", tty)
            );
        }
        for prof in &profiles {
            if let Ok(c) = fs::read_to_string(prof) {
                if c.contains("# openibox guard persistence") {
                    println!(
                        "  {} {} {}",
                        ui::dim("-", tty),
                        prof.display(),
                        ui::dim("(guard hook)", tty)
                    );
                }
            }
        }
        println!(
            "  {} {} {}",
            ui::dim("-", tty),
            app.paths.state_dir.display(),
            ui::dim("(state/log/lock)", tty)
        );
        if targets.is_empty() && !unit.exists() {
            println!("  {}", ui::dim("- (no installed command found)", tty));
        }
        if purge {
            println!(
                "  {} {} {}",
                ui::dim("-", tty),
                app.paths.config_dir.display(),
                ui::dim("(config, --purge)", tty)
            );
        } else {
            println!(
                "  {} {}",
                ui::dim("config kept:", tty),
                app.paths.config_dir.display()
            );
        }
        println!();
        println!(
            "  {}",
            ui::dim(
                &format!(
                    "run: openibox uninstall --yes{}",
                    if purge { " --purge" } else { "" }
                ),
                tty
            )
        );
        return 0;
    }

    let _ = Command::new("pkill")
        .args(["-f", "openibox-guard-loop"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let mut removed: Vec<String> = Vec::new();
    for p in &targets {
        if fs::remove_file(p).is_ok() {
            removed.push(p.to_string_lossy().to_string());
        }
    }
    if unit.exists() {
        let _ = Command::new("systemctl")
            .args(["--user", "disable", "--now", "openibox-guard.service"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if fs::remove_file(&unit).is_ok() {
            removed.push(unit.to_string_lossy().to_string());
        }
    }
    // cron entry
    if let Ok(out) = Command::new("crontab").arg("-l").output() {
        if out.status.success() {
            let cur = String::from_utf8_lossy(&out.stdout).to_string();
            let (new_cron, changed) = strip_cron_line(&cur);
            if changed {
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
                    removed.push("cron @reboot entry".to_string());
                }
            }
        }
    }
    // shell profile hooks
    for prof in &profiles {
        if let Ok(content) = fs::read_to_string(prof) {
            let (new_content, changed) = strip_profile_hook(&content);
            if changed {
                let mode = fs::metadata(prof)
                    .map(|m| m.permissions().mode() & 0o777)
                    .unwrap_or(0o644);
                if atomic_write(prof, new_content.as_bytes(), mode).is_ok() {
                    removed.push(format!("guard hook: {}", prof.display()));
                }
            }
        }
    }
    // state dir (log, lock, guard-state)
    if app.paths.state_dir.exists() && fs::remove_dir_all(&app.paths.state_dir).is_ok() {
        removed.push(app.paths.state_dir.to_string_lossy().to_string());
    }
    if purge && app.paths.config_dir.exists() && fs::remove_dir_all(&app.paths.config_dir).is_ok() {
        removed.push(app.paths.config_dir.to_string_lossy().to_string());
    }
    println!("  {} uninstalled", ui::green("✓", tty));
    for p in &removed {
        println!("  {} {}", ui::dim("- removed", tty), p);
    }
    if removed.is_empty() {
        println!("  {}", ui::dim("nothing to remove", tty));
    }
    0
}
