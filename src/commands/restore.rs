use crate::app::{env_ms, env_usize, sleep_ms, App};
use crate::commands::{account_name, err};
use crate::instabox::url_of;
use crate::runtime::connect_url;
use crate::ui;
use base64::Engine;
use std::fs;
use std::time::Duration;

pub fn run(app: &mut App, arg: Option<&str>) -> i32 {
    if !app.paths.backup_file.exists() {
        println!(
            "  {} no backup found ({})",
            ui::red("error:", app.tty),
            app.paths.backup_file.display()
        );
        println!("  {}", ui::dim("run: openibox backup first", app.tty));
        return 1;
    }
    let target = arg
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| app.cfg.active.clone());
    let Some(slot) = app.cfg.find_slot(&target) else {
        err(app, "no target box");
        return 1;
    };
    let (key, box_name) = match app.cfg.slots.get(&slot) {
        Some(s) if !s.key.is_empty() => (s.key.clone(), s.box_name.clone()),
        _ => {
            err(app, "no target box");
            return 1;
        }
    };
    let acc = account_name(app, &slot);
    println!(
        "  {} {} {}",
        ui::dim("restore to", app.tty),
        ui::bold(&acc, app.tty),
        ui::dim(&format!("· {}", box_name), app.tty)
    );
    let bytes = match fs::read(&app.paths.backup_file) {
        Ok(b) => b,
        Err(e) => {
            err(app, &format!("failed to read backup: {}", e));
            return 1;
        }
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    if !app.quiet {
        println!("  {}", ui::dim("importing 9router config...", app.tty));
    }
    let _ = app.ib.run(
        &key,
        &["exec", &box_name, "--", "rm -f /tmp/obx_restore.b64"],
        Duration::from_secs(60),
    );
    let chunk = 50000usize;
    let mut i = 0usize;
    while i < b64.len() {
        let end = (i + chunk).min(b64.len());
        let part = &b64[i..end];
        let cmd = format!("printf '%s' '{}' >> /tmp/obx_restore.b64", part);
        let out = app.ib.run(
            &key,
            &["exec", &box_name, "--", &cmd],
            Duration::from_secs(60),
        );
        if out.code != 0 {
            println!("  {} restore failed (upload)", ui::red("✗", app.tty));
            if let Some(last) = out.stderr.lines().last() {
                println!("  {}", ui::dim(&ui::truncate_visible(last, 200), app.tty));
            }
            return 1;
        }
        i = end;
    }
    let final_cmd = "base64 -d /tmp/obx_restore.b64 > /tmp/obx_restore.tgz && \
        tar xzf /tmp/obx_restore.tgz -C /data/home && \
        rm -f /tmp/obx_restore.b64 /tmp/obx_restore.tgz && \
        systemctl --user restart 9router.service 2>/dev/null || true; \
        systemctl --user restart cloudflared.service 2>/dev/null || true; sleep 6";
    let out = app.ib.run(
        &key,
        &["exec", &box_name, "--", final_cmd],
        Duration::from_secs(180),
    );
    if out.code != 0 {
        println!("  {} restore failed", ui::red("✗", app.tty));
        if let Some(last) = out.stderr.lines().last() {
            println!("  {}", ui::dim(&ui::truncate_visible(last, 200), app.tty));
        }
        return 1;
    }
    let attempts = env_usize("OPENIBOX_POLL_ATTEMPTS", 10);
    let poll_ms = env_ms("OPENIBOX_POLL_MS", 3000);
    let mut url = String::new();
    let mut healthy = false;
    for _ in 0..attempts {
        url = url_of(app.ib.as_ref(), &app.cfg, &slot);
        if !url.is_empty() && app.health.is_fully_healthy(&url) {
            healthy = true;
            break;
        }
        sleep_ms(poll_ms);
    }
    if healthy {
        let code = connect_url(app, &url, true);
        if code != 0 {
            err(app, "failed to update opencode config");
            return 1;
        }
        app.cfg.active = slot;
        if let Err(e) = app.save() {
            err(app, &e);
            return 1;
        }
        println!(
            "  {} config restored · 9router restarted · connected",
            ui::green("✓", app.tty)
        );
        println!("  {}", ui::dim(&url, app.tty));
    } else {
        println!(
            "  {} config restored · 9router restarted",
            ui::green("✓", app.tty)
        );
        println!(
            "  {}",
            ui::dim("tunnel not ready yet, run: openibox repair", app.tty)
        );
    }
    0
}
