use crate::app::App;
use crate::commands;
use crate::config::Mode;
use crate::instabox::state_of;
use crate::ui;

pub fn dispatch(app: &mut App, cmd: &str, rest: &[String]) -> i32 {
    let tty = app.tty;
    match cmd {
        "status" => commands::status::run(app),
        "key" => {
            if rest.is_empty() {
                println!("  {} openibox key <ibk_...>", ui::dim("Usage:", tty));
                return 2;
            }
            commands::key::run(app, &rest[0])
        }
        "on" | "start" => {
            if app.cfg.mode == Mode::Custom {
                println!(
                    "  {}",
                    ui::dim(
                        "note: custom mode is active (use `openibox connect auto` for Instabox mode)",
                        tty
                    )
                );
            }
            let explicit = rest.first().cloned();
            let mut slot_arg = if let Some(x) = explicit.clone() {
                x
            } else if !app.cfg.active.is_empty() {
                app.cfg.active.clone()
            } else if let Some(k) = app.cfg.keyed_slots().first() {
                k.clone()
            } else {
                app.cfg.slot_order().into_iter().next().unwrap_or_default()
            };
            if explicit.is_none() {
                let has_key = app
                    .cfg
                    .slots
                    .get(&slot_arg)
                    .map(|s| !s.key.is_empty())
                    .unwrap_or(false);
                let st = if has_key {
                    state_of(app.ib.as_ref(), &app.cfg, &slot_arg)
                } else {
                    "no key".to_string()
                };
                if st == "limit" || st == "no key" {
                    let mut picked: Option<String> = None;
                    for cand in app.cfg.keyed_slots() {
                        if cand == slot_arg {
                            continue;
                        }
                        let cst = state_of(app.ib.as_ref(), &app.cfg, &cand);
                        if matches!(
                            cst.as_str(),
                            "running" | "paused" | "suspended" | "stopped" | "no box"
                        ) {
                            picked = Some(cand);
                            break;
                        }
                    }
                    if let Some(p) = picked {
                        println!(
                            "  {} {} {} → fallback {}",
                            ui::red("!", tty),
                            slot_arg,
                            st,
                            ui::bold(&p, tty)
                        );
                        slot_arg = p;
                    }
                }
            }
            commands::on::run(app, &slot_arg, false)
        }
        "off" | "stop" | "pause" | "suspend" => commands::off::run(app),
        "guard" => crate::guard::run(app),
        "connect" => commands::connect::run(app, rest.first().map(|s| s.as_str())),
        "switch" | "fallback" => commands::switch::run(app, rest),
        "backup" => commands::backup::run(app),
        "restore" => commands::restore::run(app, rest.first().map(|s| s.as_str())),
        "remove" | "delete" | "rm" | "logout" => {
            if rest.is_empty() {
                println!("  {} openibox remove <account>", ui::dim("Usage:", tty));
                return 2;
            }
            commands::remove::run(app, &rest[0])
        }
        "doctor" => commands::doctor::run(app),
        "repair" => commands::repair::run(app),
        "enable" => commands::enable::run(app),
        "uninstall" => commands::uninstall::run(app, rest),
        "shell" => commands::shell::run(app),
        _ => {
            println!(
                "  {} {}  (try: openibox -h)",
                ui::red("unknown command:", tty),
                cmd
            );
            2
        }
    }
}
