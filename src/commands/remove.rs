use crate::app::App;
use crate::commands::{account_name, err, on, suspend_slot};
use crate::config::DEFAULT_SLOTS;
use crate::instabox::state_of;
use crate::ui;

pub fn run(app: &mut App, target: &str) -> i32 {
    let Some(slot) = app.cfg.find_slot(target) else {
        err(app, &format!("account not found: {}", target));
        return 1;
    };
    let Some(s) = app.cfg.slots.get(&slot) else {
        err(app, &format!("account not found: {}", target));
        return 1;
    };
    if s.key.is_empty() {
        err(app, &format!("account not found: {}", target));
        return 1;
    }
    let was_active = app.cfg.active == slot;
    let acc = account_name(app, &slot);
    let box_name = s.box_name.clone();
    println!(
        "  {} {} {}",
        ui::dim("removing", app.tty),
        ui::bold(&acc, app.tty),
        ui::dim(&format!("· {}", box_name), app.tty)
    );
    if !box_name.is_empty() && state_of(app.ib.as_ref(), &app.cfg, &slot) == "running" {
        let _ = suspend_slot(app, &slot);
    }
    let default_box = DEFAULT_SLOTS
        .iter()
        .find(|(id, _)| *id == slot)
        .map(|(_, b)| b.to_string())
        .unwrap_or_else(|| box_name.clone());
    {
        let s = app.cfg.ensure_slot(&slot);
        s.key.clear();
        s.account.clear();
        s.box_name = default_box;
    }
    let mut nxt = String::new();
    if was_active {
        nxt = app
            .cfg
            .keyed_slots()
            .into_iter()
            .find(|s| s != &slot)
            .unwrap_or_default();
        app.cfg.active = nxt.clone();
        app.cfg.paused = false;
    }
    if let Err(e) = app.save() {
        println!("  {} {}", ui::red("error:", app.tty), e);
        return 1;
    }
    println!(
        "  {} removed {}",
        ui::green("✓", app.tty),
        ui::bold(&acc, app.tty)
    );
    if was_active && !nxt.is_empty() {
        println!(
            "  {} {}",
            ui::dim("switching to", app.tty),
            ui::bold(&account_name(app, &nxt), app.tty)
        );
        return on::run(app, &nxt, false);
    } else if was_active {
        println!("  {}", ui::dim("no active account left", app.tty));
    }
    0
}
