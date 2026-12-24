use crate::app::App;
use crate::config::Mode;
use crate::instabox::url_of;
use crate::runtime::{connect_url, validate_url};
use crate::ui;

pub fn run(app: &mut App, arg: Option<&str>) -> i32 {
    if let Some(raw) = arg {
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case("auto") {
            app.cfg.mode = Mode::Auto;
            app.cfg.custom_url.clear();
            if let Err(e) = app.save() {
                println!("  {} {}", ui::red("error:", app.tty), e);
                return 1;
            }
            println!("  {} mode set to auto (instabox)", ui::green("✓", app.tty));
            return 0;
        }
        let url = match validate_url(raw) {
            Ok(u) => u,
            Err(e) => {
                println!("  {} {}", ui::red("error:", app.tty), e);
                return 1;
            }
        };
        app.cfg.mode = Mode::Custom;
        app.cfg.custom_url = url.clone();
        if let Err(e) = app.save() {
            println!("  {} {}", ui::red("error:", app.tty), e);
            return 1;
        }
        println!(
            "  {} {}",
            ui::dim("custom →", app.tty),
            ui::bold(&url, app.tty)
        );
        return connect_url(app, &url, false);
    }
    if app.cfg.mode == Mode::Custom && !app.cfg.custom_url.is_empty() {
        let url = app.cfg.custom_url.clone();
        println!(
            "  {} {}",
            ui::dim("custom →", app.tty),
            ui::bold(&url, app.tty)
        );
        return connect_url(app, &url, false);
    }
    let active = app.cfg.active.clone();
    if active.is_empty() || !app.cfg.slots.contains_key(&active) {
        println!("  {} no active box", ui::red("error:", app.tty));
        return 1;
    }
    let url = url_of(app.ib.as_ref(), &app.cfg, &active);
    if url.is_empty() {
        println!(
            "  {} no tunnel found (run: openibox on)",
            ui::red("error:", app.tty)
        );
        return 1;
    }
    let acc = app
        .cfg
        .slots
        .get(&active)
        .map(|s| {
            if s.account.is_empty() {
                active.clone()
            } else {
                s.account.clone()
            }
        })
        .unwrap_or(active);
    println!(
        "  {} {}",
        ui::dim("auto →", app.tty),
        ui::bold(&acc, app.tty)
    );
    connect_url(app, &url, false)
}
