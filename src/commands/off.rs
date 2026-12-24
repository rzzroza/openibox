use crate::app::App;
use crate::ui;
use std::time::Duration;

pub fn run(app: &mut App) -> i32 {
    let slot = if !app.cfg.active.is_empty() {
        app.cfg.active.clone()
    } else {
        app.cfg.slot_order().into_iter().next().unwrap_or_default()
    };
    let Some(s) = app.cfg.slots.get(&slot) else {
        println!("  {} no active box", ui::red("error:", app.tty));
        return 1;
    };
    if s.box_name.is_empty() {
        println!("  {} no active box", ui::red("error:", app.tty));
        return 1;
    }
    let acc = if s.account.is_empty() {
        slot.clone()
    } else {
        s.account.clone()
    };
    println!("  {} {}", ui::bold("stopping", app.tty), acc);
    let out = app
        .ib
        .run(&s.key, &["suspend", &s.box_name], Duration::from_secs(120));
    if out.code != 0 {
        println!("  {} failed to suspend", ui::red("✗", app.tty));
        return 1;
    }
    app.cfg.paused = true;
    if let Err(e) = app.save() {
        println!("  {} {}", ui::red("error:", app.tty), e);
        return 1;
    }
    println!("  {} paused (manual off)", ui::green("✓", app.tty));
    println!(
        "  {}",
        ui::dim("guard will not auto-resume until: openibox on", app.tty)
    );
    0
}
