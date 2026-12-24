use crate::app::{env_ms, sleep_ms, App};
use crate::commands::{err, on, switch};
use crate::config::Mode;
use crate::instabox::{state_of, url_of};
use crate::opencode::opencode_base;
use crate::runtime::{connect_url, enforce_single, ensure_guard, normalize_base, refresh_tunnel};
use crate::ui;

pub fn run(app: &mut App) -> i32 {
    let tty = app.tty;
    println!();
    println!("  {}", ui::bold("openibox repair", tty));
    if app.cfg.mode == Mode::Custom && !app.cfg.custom_url.is_empty() {
        let url = app.cfg.custom_url.clone();
        let code = connect_url(app, &url, false);
        let ok = app.health.is_fully_healthy(&url);
        if ok && code == 0 {
            println!("  {} custom endpoint+upstream healthy", ui::green("✓", tty));
        } else {
            println!("  {} custom endpoint unhealthy: {}", ui::red("!", tty), url);
        }
        ensure_guard(app);
        return if ok && code == 0 { 0 } else { 1 };
    }

    if app.cfg.paused {
        println!(
            "  {} manual off active (run: openibox on)",
            ui::red("!", tty)
        );
        return 1;
    }
    let active = app.cfg.active.clone();
    let valid = app
        .cfg
        .slots
        .get(&active)
        .map(|s| !s.key.is_empty())
        .unwrap_or(false);
    if !valid {
        println!("  {} no active account configured", ui::red("!", tty));
        return 1;
    }
    enforce_single(app, &active);
    let mut st = state_of(app.ib.as_ref(), &app.cfg, &active);
    if st == "unknown" {
        sleep_ms(env_ms("OPENIBOX_REPAIR_RETRY_MS", 2000));
        st = state_of(app.ib.as_ref(), &app.cfg, &active);
    }
    if st == "limit" || st == "no box" {
        println!("  {} active issue: {} → switching", ui::red("!", tty), st);
        return switch::switch_next(app, false);
    }
    if st != "running" {
        println!(
            "  {}",
            ui::dim(&format!("active not running ({}), starting...", st), tty)
        );
        return on::run(app, &active, false);
    }
    let url = url_of(app.ib.as_ref(), &app.cfg, &active);
    if url.is_empty() || !app.health.is_fully_healthy(&url) {
        let new_url = refresh_tunnel(app, &active, false);
        if !new_url.is_empty() && app.health.is_fully_healthy(&new_url) {
            let code = connect_url(app, &new_url, true);
            if code != 0 {
                err(app, "failed to update opencode config");
                return 1;
            }
            app.cfg.active = active.clone();
            if let Err(e) = app.save() {
                err(app, &e);
                return 1;
            }
            enforce_single(app, &active);
            ensure_guard(app);
            println!("  {} tunnel refreshed", ui::green("✓", tty));
            println!("  {}", ui::dim(&new_url, tty));
            println!("  {}", ui::dim("restart opencode to apply new URL", tty));
            return 0;
        }
        println!(
            "  {} tunnel could not be repaired automatically",
            ui::red("!", tty)
        );
        println!(
            "  {} or {}",
            ui::dim("try: openibox on", tty),
            ui::dim("openibox switch", tty)
        );
        return 1;
    }
    let want = normalize_base(&url);
    let have = opencode_base(&app.oc_paths);
    if have.trim_end_matches('/') != want {
        let code = connect_url(app, &url, true);
        if code != 0 {
            err(app, "failed to update opencode config");
            return 1;
        }
        println!("  {} config synced", ui::green("✓", tty));
    } else {
        println!("  {} already healthy", ui::green("✓", tty));
    }
    ensure_guard(app);
    println!("  {}", ui::dim(&url, tty));
    0
}
