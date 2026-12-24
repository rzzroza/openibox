use crate::accounts::{classify_account, parallel_checks, DoctorLevel};
use crate::app::App;
use crate::opencode::opencode_base;
use crate::runtime::{guard_running, normalize_base};
use crate::ui;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn which(bin: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let p = dir.join(bin);
        fs::metadata(&p)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

pub fn run(app: &App) -> i32 {
    let tty = app.tty;
    let mut failures = 0usize;
    println!();
    let w = ui::term_width().min(52);
    println!("  {}", ui::dim(&"─".repeat(w), tty));
    println!("  {}", ui::bold("openibox doctor", tty));
    println!("  {}", ui::dim(&"─".repeat(w), tty));

    let ok = |msg: &str| println!("  {} {}", ui::green("✓", tty), msg);
    let bad = |msg: &str| println!("  {} {}", ui::red("✗", tty), msg);
    let info = |msg: &str| println!("  {} {}", ui::dim("·", tty), msg);

    if which("instabox") {
        ok("instabox installed");
    } else {
        bad("instabox missing");
        failures += 1;
    }

    info(&format!("config: {}", app.paths.env_file.display()));
    info(&format!("mode: {}", app.cfg.mode.as_str()));
    if app.cfg.mode == crate::config::Mode::Custom {
        info(&format!("custom url: {}", app.cfg.custom_url));
    }

    if guard_running() {
        ok("guard running");
    } else {
        bad("guard not running (run: openibox on)");
        failures += 1;
    }

    let base = opencode_base(&app.oc_paths);
    if !base.is_empty() {
        ok(&format!("opencode baseURL: {}", base));
    } else {
        bad("opencode 9router baseURL not found");
        failures += 1;
    }

    if app.paths.backup_file.exists() {
        let kb = fs::metadata(&app.paths.backup_file)
            .map(|m| m.len() / 1024)
            .unwrap_or(0);
        ok(&format!(
            "backup: {} ({} KB)",
            app.paths.backup_file.display(),
            kb
        ));
    } else {
        info("backup: none (run: openibox backup)");
    }

    println!();
    let tw = ui::term_width();
    let max_line = tw.saturating_sub(4).max(16);
    let results = parallel_checks(&app.cfg, &app.health, tty);
    for r in &results {
        let mark = if r.slot == app.cfg.active {
            " (active)"
        } else {
            ""
        };
        let level = classify_account(r);
        match level {
            DoctorLevel::Info if r.state_plain == "no key" => {
                info(&ui::truncate_visible(
                    &format!("{} · no key{}", r.acc, mark),
                    max_line,
                ));
            }
            DoctorLevel::Info => {
                info(&ui::truncate_visible(
                    &format!("{} · {} · standby{}", r.acc, r.box_name, mark),
                    max_line,
                ));
            }
            DoctorLevel::Ok => {
                ok(&ui::truncate_visible(
                    &format!("{} · {} · running · healthy{}", r.acc, r.box_name, mark),
                    max_line,
                ));
                info(&format!(
                    "  {}",
                    ui::truncate_visible(&r.url, max_line.saturating_sub(2))
                ));
                let want = normalize_base(&r.url);
                if base.trim_end_matches('/') != want {
                    bad(&format!("  config mismatch (opencode={})", base));
                    failures += 1;
                }
            }
            DoctorLevel::Bad => {
                failures += 1;
                if r.running {
                    if r.url.is_empty() {
                        bad(&ui::truncate_visible(
                            &format!("{} · {} · running · no tunnel{}", r.acc, r.box_name, mark),
                            max_line,
                        ));
                    } else {
                        bad(&ui::truncate_visible(
                            &format!("{} · {} · running · unhealthy{}", r.acc, r.box_name, mark),
                            max_line,
                        ));
                        info(&format!(
                            "  {}",
                            ui::truncate_visible(&r.url, max_line.saturating_sub(2))
                        ));
                    }
                } else if r.state_plain == "limit" {
                    bad(&ui::truncate_visible(
                        &format!("{} · {} · LIMIT{}", r.acc, r.box_name, mark),
                        max_line,
                    ));
                } else {
                    bad(&ui::truncate_visible(
                        &format!("{} · {} · {}{}", r.acc, r.box_name, r.state_plain, mark),
                        max_line,
                    ));
                }
            }
        }
    }
    println!("  {}", ui::dim(&"─".repeat(w), tty));

    if app.paths.guard_log.exists() {
        if let Ok(text) = fs::read_to_string(&app.paths.guard_log) {
            let lines: Vec<&str> = text.lines().collect();
            if !lines.is_empty() {
                println!();
                println!("  {}", ui::dim("guard log (last 5):", tty));
                let start = lines.len().saturating_sub(5);
                for line in &lines[start..] {
                    let shown = ui::truncate_visible(line, tw.saturating_sub(6).max(10));
                    println!("    {}", ui::dim(&shown, tty));
                }
            }
        }
    }
    println!();
    if failures > 0 {
        1
    } else {
        0
    }
}
