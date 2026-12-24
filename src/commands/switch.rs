use crate::app::App;
use crate::commands::{err, on};
use crate::instabox::state_of;
use crate::ui;

pub fn run(app: &mut App, args: &[String]) -> i32 {
    let target = args
        .first()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !target.is_empty() {
        let Some(picked) = app.cfg.find_slot(&target) else {
            if !app.quiet {
                err(app, &format!("account not found: {}", target));
                println!(
                    "  {} {}",
                    ui::dim("use: openibox status", app.tty),
                    ui::dim("to see accounts", app.tty)
                );
            }
            return 2;
        };
        return on::run(app, &picked, false);
    }
    switch_next(app, app.quiet)
}

pub fn switch_next(app: &mut App, quiet: bool) -> i32 {
    let active = app.cfg.active.clone();
    let mut order = app.cfg.keyed_slots();
    if let Some(i) = order.iter().position(|s| *s == active) {
        order.remove(i);
        if !order.is_empty() {
            let len = order.len();
            order.rotate_left(i % len);
        }
    }
    for s in &order {
        let st = state_of(app.ib.as_ref(), &app.cfg, s);
        if st == "limit" || st == "unknown" {
            continue;
        }
        return on::run(app, s, quiet);
    }
    if let Some(s) = order.first() {
        return on::run(app, s, quiet);
    }
    if !quiet {
        err(app, "no other box configured");
    }
    1
}
