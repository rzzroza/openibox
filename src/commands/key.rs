use crate::app::App;
use crate::config::Config;
use crate::instabox::{ensure_box, list_boxes};
use crate::ui;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySelection {
    pub slot: String,
    pub box_name: String,
    pub create_box: bool,
}

/// Pick a free slot for a new key. Never overwrites an existing keyed slot.
pub fn select_slot_for_key(cfg: &Config, boxes: &[Value]) -> KeySelection {
    let slot = cfg.next_free_slot();
    let default_box = cfg
        .slots
        .get(&slot)
        .map(|s| s.box_name.clone())
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| format!("openibox-{}", slot.trim_start_matches("acc")));
    if let Some(b) = boxes.first() {
        let mut name = b
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            name = b
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }
        if !name.is_empty() {
            return KeySelection {
                slot,
                box_name: name,
                create_box: false,
            };
        }
    }
    KeySelection {
        slot,
        box_name: default_box,
        create_box: true,
    }
}

pub fn run(app: &mut App, token: &str) -> i32 {
    let token = token.trim();
    if !token.starts_with("ibk_") {
        println!(
            "  {} key must start with 'ibk_'",
            ui::red("error:", app.tty)
        );
        return 1;
    }
    if token.len() < 10 {
        println!(
            "  {} key too short (min 10 chars)",
            ui::red("error:", app.tty)
        );
        return 1;
    }
    if token.chars().any(|c| c.is_whitespace()) {
        println!(
            "  {} key must not contain spaces",
            ui::red("error:", app.tty)
        );
        return 1;
    }
    for slot in app.cfg.slot_order() {
        if app.cfg.slots[&slot].key == token {
            let acc = crate::commands::account_name(app, &slot);
            println!(
                "  {} {}",
                ui::dim("key already configured →", app.tty),
                ui::bold(&acc, app.tty)
            );
            return crate::commands::on::run(app, &slot, false);
        }
    }
    if !app.quiet {
        println!("  {}", ui::dim("checking key...", app.tty));
    }
    let boxes = match list_boxes(app.ib.as_ref(), token) {
        Ok(b) => b,
        Err(err) => {
            println!(
                "  {} invalid key or instabox error",
                ui::red("error:", app.tty)
            );
            if let Some(last) = err.lines().last() {
                println!("  {}", ui::dim(&ui::truncate_visible(last, 200), app.tty));
            }
            return 1;
        }
    };
    let sel = select_slot_for_key(&app.cfg, &boxes);
    if sel.create_box {
        println!(
            "  {} {}",
            ui::dim("no box found → creating", app.tty),
            ui::bold(&sel.box_name, app.tty)
        );
        if let Err(msg) = ensure_box(app.ib.as_ref(), token, &sel.box_name) {
            println!("  {} failed to create box", ui::red("error:", app.tty));
            if let Some(last) = msg.lines().last() {
                println!("  {}", ui::dim(&ui::truncate_visible(last, 200), app.tty));
            }
            return 1;
        }
        println!("  {} box created", ui::green("✓", app.tty));
    }
    let slot = sel.slot;
    {
        let s = app.cfg.ensure_slot(&slot);
        s.key = token.to_string();
        s.box_name = sel.box_name.clone();
    }
    app.cfg.active = slot.clone();
    if let Err(e) = app.save() {
        println!("  {} {}", ui::red("error:", app.tty), e);
        return 1;
    }
    let acc = crate::commands::account_name(app, &slot);
    println!(
        "  {} key saved → {} ({})",
        ui::green("✓", app.tty),
        ui::bold(&acc, app.tty),
        ui::dim(&sel.box_name, app.tty)
    );
    crate::commands::on::run(app, &slot, false)
}
