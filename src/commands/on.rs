use crate::app::{env_ms, env_usize, sleep_ms, App};
use crate::instabox::{ensure_box, state_of, url_of};
use crate::runtime::{bootstrap_script, connect_url, enforce_single, ensure_guard};
use crate::ui;
use std::time::{Duration, Instant};

pub fn run(app: &mut App, slot_arg: &str, quiet: bool) -> i32 {
    let Some(slot) = app.cfg.find_slot(slot_arg) else {
        println!("  {} unknown box '{}'", ui::red("✗", app.tty), slot_arg);
        return 1;
    };
    let (key, box_name, acc) = match app.cfg.slots.get(&slot) {
        Some(s) => (
            s.key.clone(),
            s.box_name.clone(),
            if s.account.is_empty() {
                slot.clone()
            } else {
                s.account.clone()
            },
        ),
        None => {
            println!("  {} unknown box '{}'", ui::red("✗", app.tty), slot_arg);
            return 1;
        }
    };
    if key.is_empty() {
        println!("  {} slot {} has no API key", ui::red("✗", app.tty), slot);
        return 1;
    }
    if app.cfg.paused {
        app.cfg.paused = false;
        if let Err(e) = app.save() {
            println!("  {} {}", ui::red("error:", app.tty), e);
            return 1;
        }
    }
    if !quiet {
        print!("{}", ui::banner(app.tty));
        println!(
            "  {}  {} {}\n",
            ui::dim("target", app.tty),
            ui::bold(&acc, app.tty),
            ui::dim(&format!("· {}", box_name), app.tty)
        );
    }
    let t0 = Instant::now();

    let start = app
        .ib
        .run(&key, &["start", &box_name], Duration::from_secs(120));
    let blob = start.combined_lower();
    let not_found =
        blob.contains("not_found") || blob.contains("no sandbox") || blob.contains("no machine");
    if !not_found {
        let _ = app
            .ib
            .run(&key, &["resume", &box_name], Duration::from_secs(120));
    }
    if not_found {
        if !quiet {
            println!(
                "  {}",
                ui::dim(&format!("creating box {}...", box_name), app.tty)
            );
        }
        if let Err(msg) = ensure_box(app.ib.as_ref(), &key, &box_name) {
            println!(
                "  {} failed to create box (retry: openibox on)",
                ui::red("✗", app.tty)
            );
            if let Some(last) = msg.lines().last() {
                println!("  {}", ui::dim(&ui::truncate_visible(last, 200), app.tty));
            }
            return 1;
        }
        println!("  {} box created", ui::green("✓", app.tty));
    }

    let wait_attempts = env_usize("OPENIBOX_WAIT_ATTEMPTS", 30);
    let wait_ms = env_ms("OPENIBOX_WAIT_MS", 2000);
    let mut ready = false;
    for _ in 0..wait_attempts {
        if state_of(app.ib.as_ref(), &app.cfg, &slot) == "running" {
            ready = true;
            break;
        }
        sleep_ms(wait_ms);
    }
    if !ready {
        println!(
            "  {} box failed to start (retry: openibox on)",
            ui::red("✗", app.tty)
        );
        return 1;
    }

    let script = bootstrap_script();
    let _ = app.ib.run(
        &key,
        &["exec", &box_name, "--", &script],
        Duration::from_secs(180),
    );
    let attempts = env_usize("OPENIBOX_POLL_ATTEMPTS", 20);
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
    if !healthy {
        let _ = app.ib.run(
            &key,
            &[
                "exec",
                &box_name,
                "--",
                "systemctl --user restart cloudflared.service 2>/dev/null || true",
            ],
            Duration::from_secs(60),
        );
        let recovery_attempts = env_usize("OPENIBOX_RECOVERY_ATTEMPTS", 10);
        for _ in 0..recovery_attempts {
            sleep_ms(poll_ms);
            let url2 = url_of(app.ib.as_ref(), &app.cfg, &slot);
            let candidate = if url2.is_empty() { url.clone() } else { url2 };
            if !candidate.is_empty() && app.health.is_fully_healthy(&candidate) {
                url = candidate;
                healthy = true;
                break;
            }
        }
        if !healthy {
            if url.is_empty() {
                println!(
                    "  {} running, tunnel not ready yet (retry: openibox on)",
                    ui::red("!", app.tty)
                );
            } else {
                println!(
                    "  {} tunnel/upstream not healthy yet: {} (retry: openibox on)",
                    ui::red("!", app.tty),
                    url
                );
            }
            app.cfg.active = slot;
            if let Err(e) = app.save() {
                println!("  {} {}", ui::red("error:", app.tty), e);
            }
            enforce_single(app, &app.cfg.active.clone());
            ensure_guard(app);
            return 1;
        }
    }

    let connect_code = connect_url(app, &url, true);
    app.cfg.active = slot.clone();
    if let Err(e) = app.save() {
        println!("  {} {}", ui::red("error:", app.tty), e);
        return 1;
    }
    enforce_single(app, &slot);
    ensure_guard(app);
    if connect_code != 0 {
        println!(
            "  {} tunnel ready but failed to update opencode config",
            ui::red("✗", app.tty)
        );
        println!("  {}", ui::dim(&url, app.tty));
        return 1;
    }
    println!(
        "\n  {} {} {} opencode - 9router connected {} guard on",
        ui::green("✓", app.tty),
        ui::bold("online", app.tty),
        ui::dim("·", app.tty),
        ui::dim("·", app.tty)
    );
    println!("  {}", ui::dim(&url, app.tty));
    println!(
        "  {}\n",
        ui::dim(&format!("ready in {}s", t0.elapsed().as_secs()), app.tty)
    );
    0
}
