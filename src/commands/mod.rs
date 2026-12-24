pub mod backup;
pub mod connect;
pub mod doctor;
pub mod enable;
pub mod key;
pub mod off;
pub mod on;
pub mod remove;
pub mod repair;
pub mod restore;
pub mod shell;
pub mod status;
pub mod switch;
pub mod uninstall;

use crate::app::App;
use crate::ui;
use std::time::Duration;

pub fn account_name(app: &App, slot: &str) -> String {
    app.cfg
        .slots
        .get(slot)
        .map(|s| {
            if s.account.is_empty() {
                slot.to_string()
            } else {
                s.account.clone()
            }
        })
        .unwrap_or_else(|| slot.to_string())
}

pub fn suspend_slot(app: &App, slot: &str) -> bool {
    let Some(s) = app.cfg.slots.get(slot) else {
        return false;
    };
    if s.box_name.is_empty() {
        return false;
    }
    let out = app
        .ib
        .run(&s.key, &["suspend", &s.box_name], Duration::from_secs(60));
    out.code == 0
}

pub fn err(app: &App, msg: &str) {
    println!("  {} {}", ui::red("error:", app.tty), msg);
}
