use crate::app::{env_ms, now_timestamp, sleep_ms, App};
use crate::commands::{account_name, switch};
use crate::config::Mode;
use crate::fsutil::atomic_write;
use crate::health::UpstreamStatus;
use crate::instabox::{state_of, url_of};
use crate::opencode::opencode_base;
use crate::runtime::{connect_url, enforce_single, ensure_guard, normalize_base, refresh_tunnel};
use crate::ui;
use std::collections::HashMap;
use std::fs;
use std::time::Duration;

type GuardState = HashMap<String, String>;

pub const MAX_GUARD_LOG_BYTES: u64 = 1_000_000;

/// Rotate the guard log once it exceeds `max_bytes` (guard.log -> guard.log.1).
pub fn rotate_log_if_needed(path: &std::path::Path, max_bytes: u64) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() <= max_bytes {
        return false;
    }
    let mut rotated = path.as_os_str().to_os_string();
    rotated.push(".1");
    fs::rename(path, std::path::PathBuf::from(rotated)).is_ok()
}

fn load_state(app: &App) -> GuardState {
    fs::read_to_string(&app.paths.guard_state)
        .ok()
        .and_then(|t| serde_json::from_str::<GuardState>(&t).ok())
        .unwrap_or_default()
}

fn save_state(app: &App, state: &GuardState) {
    if let Ok(text) = serde_json::to_string_pretty(state) {
        if let Err(e) = atomic_write(&app.paths.guard_state, text.as_bytes(), 0o600) {
            eprintln!("[{}] guard: failed to save state: {}", now_timestamp(), e);
        }
    }
}

fn log_once(app: &App, state: &mut GuardState, key: &str, state_key: &str, msg: &str) {
    if state.get(key).map(|s| s.as_str()) != Some(state_key) {
        println!("[{}] {}", now_timestamp(), msg);
        state.insert(key.to_string(), state_key.to_string());
        save_state(app, state);
    }
}

pub fn run(app: &mut App) -> i32 {
    let tty = app.tty;
    let _ = rotate_log_if_needed(&app.paths.guard_log, MAX_GUARD_LOG_BYTES);
    let mut state = load_state(app);

    if app.cfg.mode == Mode::Custom && !app.cfg.custom_url.is_empty() {
        let url = app.cfg.custom_url.clone();
        let ok = app.health.is_fully_healthy(&url);
        let want = normalize_base(&url);
        let have = opencode_base(&app.oc_paths);
        if have.trim_end_matches('/') != want {
            let _ = connect_url(app, &url, true);
        }
        let state_key = if ok {
            "custom_healthy"
        } else {
            "custom_unhealthy"
        };
        let msg = if ok {
            format!(
                "  {} {} {}",
                ui::green("✓", tty),
                ui::bold("custom", tty),
                ui::dim("· healthy", tty)
            )
        } else {
            format!("  {} custom endpoint unhealthy: {}", ui::red("!", tty), url)
        };
        log_once(app, &mut state, "custom", state_key, &msg);
        return 0;
    }

    let active = app.cfg.active.clone();
    let slot = if app.cfg.slots.contains_key(&active) {
        active.clone()
    } else {
        String::new()
    };
    let has_key = app
        .cfg
        .slots
        .get(&slot)
        .map(|s| !s.key.is_empty())
        .unwrap_or(false);
    if slot.is_empty() || !has_key {
        let key = if slot.is_empty() {
            "global".to_string()
        } else {
            slot.clone()
        };
        let msg = format!(
            "  {} active issue: no active key → auto-switch",
            ui::red("!", tty)
        );
        log_once(app, &mut state, &key, "no_active_key", &msg);
        return switch::switch_next(app, true);
    }

    if app.cfg.paused {
        let msg = format!(
            "  {} {}",
            ui::bold("off", tty),
            ui::dim(
                "manual pause active, skipping guard (run: openibox on)",
                tty
            )
        );
        log_once(app, &mut state, &slot, "manual_off", &msg);
        return 0;
    }

    enforce_single(app, &slot);

    let url0 = url_of(app.ib.as_ref(), &app.cfg, &slot);
    if !url0.is_empty() {
        let _ = app.health.keep_alive(&url0);
    }

    let mut st = state_of(app.ib.as_ref(), &app.cfg, &slot);
    if st == "unknown" {
        sleep_ms(env_ms("OPENIBOX_GUARD_RETRY_MS", 3000));
        st = state_of(app.ib.as_ref(), &app.cfg, &slot);
    }

    let mut reason: Option<String> = None;
    if st == "limit" || st == "no box" {
        reason = Some(st.clone());
    } else if st == "unknown" {
        let state_key = format!("{}:unknown", slot);
        let msg = if tty {
            format!(
                "  {} {} {}",
                ui::dim("!", tty),
                ui::bold(&account_name(app, &slot), tty),
                ui::dim("· state unknown (transient), skip", tty)
            )
        } else {
            format!(
                "  ! {} · state unknown (transient), skip",
                account_name(app, &slot)
            )
        };
        log_once(app, &mut state, &slot, &state_key, &msg);
        return 0;
    } else if matches!(st.as_str(), "suspended" | "paused" | "stopped") {
        let box_name = app
            .cfg
            .slots
            .get(&slot)
            .map(|s| s.box_name.clone())
            .unwrap_or_default();
        if !box_name.is_empty() {
            let state_key = format!("{}:{}", slot, st);
            let msg = format!(
                "  {} {} {}",
                ui::dim("!", tty),
                ui::bold(&account_name(app, &slot), tty),
                ui::dim(&format!("· {}, trying to resume...", st), tty)
            );
            log_once(app, &mut state, &slot, &state_key, &msg);
            let key = app.cfg.slots[&slot].key.clone();
            let out = app
                .ib
                .run(&key, &["resume", &box_name], Duration::from_secs(120));
            if out.code == 0 {
                sleep_ms(env_ms("OPENIBOX_GUARD_RESUME_MS", 5000));
                let st2 = state_of(app.ib.as_ref(), &app.cfg, &slot);
                if st2 == "running" {
                    let url2 = url_of(app.ib.as_ref(), &app.cfg, &slot);
                    if !url2.is_empty() && app.health.is_fully_healthy(&url2) {
                        let healthy_key = format!("{}:healthy", slot);
                        let msg = format!(
                            "  {} {} {}",
                            ui::green("✓", tty),
                            ui::bold(&account_name(app, &slot), tty),
                            ui::dim("· resumed & healthy", tty)
                        );
                        log_once(app, &mut state, &slot, &healthy_key, &msg);
                        return 0;
                    }
                }
                reason = Some(st.clone());
            } else {
                reason = Some(st.clone());
            }
        } else {
            reason = Some(st.clone());
        }
    } else if st != "running" {
        reason = Some(st.clone());
    } else {
        let url = url_of(app.ib.as_ref(), &app.cfg, &slot);
        if url.is_empty() {
            reason = Some("no tunnel".to_string());
        } else if !app.health.tunnel_healthy(&url) {
            reason = Some("unhealthy".to_string());
        } else {
            match app.health.upstream_status(&url) {
                UpstreamStatus::Healthy => {}
                UpstreamStatus::Limit => reason = Some("limit".to_string()),
                UpstreamStatus::Down => reason = Some("unhealthy".to_string()),
            }
        }
    }

    if matches!(reason.as_deref(), Some("no tunnel") | Some("unhealthy")) && st == "running" {
        let new_url = refresh_tunnel(app, &slot, !tty);
        if !new_url.is_empty() && app.health.is_fully_healthy(&new_url) {
            if connect_url(app, &new_url, true) != 0 {
                eprintln!(
                    "[{}] guard: failed to update opencode config",
                    now_timestamp()
                );
            }
            app.cfg.active = slot.clone();
            if let Err(e) = app.save() {
                eprintln!("[{}] guard: failed to save config: {}", now_timestamp(), e);
            }
            enforce_single(app, &slot);
            ensure_guard(app);
            let healthy_key = format!("{}:healthy", slot);
            let msg = if tty {
                format!(
                    "  {} {} {}",
                    ui::green("✓", tty),
                    ui::bold(&account_name(app, &slot), tty),
                    ui::dim("· tunnel refreshed", tty)
                )
            } else {
                format!(
                    "  ✓ {} · tunnel refreshed · {}",
                    account_name(app, &slot),
                    new_url
                )
            };
            log_once(app, &mut state, &slot, &healthy_key, &msg);
            if tty {
                println!("[{}]   {}", now_timestamp(), ui::dim(&new_url, tty));
                println!(
                    "[{}]   {}",
                    now_timestamp(),
                    ui::dim("restart opencode to apply new URL", tty)
                );
            }
            return 0;
        }
        reason = Some("tunnel unrecoverable".to_string());
    }

    let Some(reason) = reason else {
        let url = url_of(app.ib.as_ref(), &app.cfg, &slot);
        let want = normalize_base(&url);
        let have = opencode_base(&app.oc_paths);
        let synced = !url.is_empty() && have.trim_end_matches('/') != want;
        if synced {
            let _ = connect_url(app, &url, true);
        }
        let healthy_key = format!("{}:healthy", slot);
        let msg = if synced {
            if tty {
                format!(
                    "  {} {} {}",
                    ui::green("✓", tty),
                    ui::bold(&account_name(app, &slot), tty),
                    ui::dim("· healthy · config synced", tty)
                )
            } else {
                format!("  ✓ {} · healthy · config synced", account_name(app, &slot))
            }
        } else if tty {
            format!(
                "  {} {} {}",
                ui::green("✓", tty),
                ui::bold(&account_name(app, &slot), tty),
                ui::dim("· healthy", tty)
            )
        } else {
            format!("  ✓ {} · healthy", account_name(app, &slot))
        };
        log_once(app, &mut state, &slot, &healthy_key, &msg);
        return 0;
    };

    let state_key = format!("{}:{}", slot, reason);
    let msg = format!(
        "  {} active issue: {} → auto-switch",
        ui::red("!", tty),
        reason
    );
    log_once(app, &mut state, &slot, &state_key, &msg);
    switch::switch_next(app, true)
}
