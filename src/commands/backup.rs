use crate::app::App;
use crate::commands::{account_name, err};
use crate::fsutil::atomic_write;
use crate::ui;
use base64::Engine;
use std::time::Duration;

pub fn run(app: &App) -> i32 {
    let active = app.cfg.active.clone();
    let Some(s) = app.cfg.slots.get(&active) else {
        err(app, "no active box");
        return 1;
    };
    if s.key.is_empty() {
        err(app, "no active box");
        return 1;
    }
    let box_name = s.box_name.clone();
    let acc = account_name(app, &active);
    println!(
        "  {} {} {}",
        ui::dim("backup from", app.tty),
        ui::bold(&acc, app.tty),
        ui::dim(&format!("· {}", box_name), app.tty)
    );
    if !app.quiet {
        println!("  {}", ui::dim("exporting 9router config...", app.tty));
    }
    let cmd = "tar czf - -C /data/home .9router 2>/dev/null | base64 | tr -d '\\n'";
    let out = app.ib.run(
        &s.key,
        &["exec", &box_name, "--", cmd],
        Duration::from_secs(120),
    );
    let raw: String = out
        .stdout
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("");
    if out.code != 0 || raw.is_empty() {
        println!("  {} backup failed", ui::red("✗", app.tty));
        if let Some(last) = out.stderr.lines().last() {
            println!("  {}", ui::dim(&ui::truncate_visible(last, 200), app.tty));
        }
        return 1;
    }
    let data = match base64::engine::general_purpose::STANDARD.decode(raw.as_bytes()) {
        Ok(d) => d,
        Err(e) => {
            println!("  {} backup decode failed: {}", ui::red("✗", app.tty), e);
            return 1;
        }
    };
    if let Err(e) = atomic_write(&app.paths.backup_file, &data, 0o600) {
        err(app, &format!("failed to write backup: {}", e));
        return 1;
    }
    println!(
        "  {} saved {} ({} KB)",
        ui::green("✓", app.tty),
        ui::dim(&app.paths.backup_file.to_string_lossy(), app.tty),
        data.len() / 1024
    );
    0
}
