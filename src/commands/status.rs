use crate::accounts::parallel_checks;
use crate::app::{now_hhmm, App};
use crate::runtime::guard_running;
use crate::ui;

pub fn run(app: &App) -> i32 {
    let tty = app.tty;
    println!();
    if app.cfg.mode == crate::config::Mode::Custom && !app.cfg.custom_url.is_empty() {
        let url = app.cfg.custom_url.clone();
        let tw = ui::term_width();
        let w = tw.min(52);
        println!("  {}", ui::dim(&"─".repeat(w), tty));
        println!(
            "  {}    {} {}",
            ui::dim("MODE", tty),
            ui::bold("custom", tty),
            ui::dim("(manual 9router endpoint)", tty)
        );
        let ok = app.health.is_fully_healthy(&url);
        let state = if ok {
            ui::green("healthy", tty)
        } else {
            ui::red("unhealthy", tty)
        };
        println!(
            "  {}     {}",
            ui::dim("URL", tty),
            ui::dim(&ui::truncate_visible(&url, tw.saturating_sub(10)), tty)
        );
        println!("  {}   {}", ui::dim("STATE", tty), state);
        println!("  {}", ui::dim(&"─".repeat(w), tty));
        let guard_on = guard_running();
        let guard = if guard_on {
            ui::green("on", tty)
        } else {
            ui::red("off", tty)
        };
        let hint = if guard_on {
            String::new()
        } else {
            ui::red(" · run: openibox on", tty)
        };
        let ts = ui::dim(&format!("last check {}", now_hhmm()), tty);
        println!(
            "  {} {}{} {} {}",
            ui::dim("guard", tty),
            guard,
            hint,
            ui::dim("·", tty),
            ts
        );
        println!();
        return 0;
    }

    let slot_list = app.cfg.slot_order();
    let results = parallel_checks(&app.cfg, &app.health, tty);
    let count_state = |label: &str| results.iter().filter(|r| r.state_plain == label).count();
    let on_count = count_state("on");
    let pause_count = count_state("pause");
    let limit_count = count_state("limit");
    let off_count = count_state("off");
    let tw = ui::term_width();
    let w = tw.min(52);
    println!("  {}", ui::dim(&"─".repeat(w), tty));
    println!(
        "{}",
        ui::row(
            &ui::dim(" ", tty),
            &ui::dim("ACCOUNT", tty),
            &ui::dim("BOX", tty),
            &ui::dim("STATE", tty),
            "",
            tw
        )
    );
    for r in &results {
        println!(
            "{}",
            ui::row(
                &r.dot,
                &ui::bold(&r.acc, tty),
                &ui::dim(&r.box_name, tty),
                &r.state_colored,
                &r.mark,
                tw
            )
        );
        if !r.url.is_empty() {
            let shown = ui::truncate_visible(&r.url, tw.saturating_sub(6));
            println!("    {}", ui::dim(&shown, tty));
        }
    }
    println!("  {}", ui::dim(&"─".repeat(w), tty));
    let guard_on = guard_running();
    let guard = if guard_on {
        ui::green("on", tty)
    } else {
        ui::red("off", tty)
    };
    let hint = if guard_on {
        String::new()
    } else {
        ui::red(" · run: openibox on", tty)
    };
    let ts = ui::dim(&format!("last check {}", now_hhmm()), tty);
    println!(
        "  {} {}{} {} {}",
        ui::dim(
            &format!(
                "{} accounts · {} on · {} pause · {} limit · {} off · guard",
                slot_list.len(),
                on_count,
                pause_count,
                limit_count,
                off_count
            ),
            tty
        ),
        guard,
        hint,
        ui::dim("·", tty),
        ts
    );
    println!();
    0
}
