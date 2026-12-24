use openibox::app::App;
use openibox::cli;
use openibox::lock::FileLock;
use openibox::ui;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

fn which(bin: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let p = dir.join(bin);
        fs::metadata(&p)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

fn real_main() -> i32 {
    let parsed = cli::parse_args(std::env::args().skip(1).collect());
    let tty = ui::color_enabled();
    let quiet = parsed.quiet;

    match parsed.cmd.as_str() {
        "-h" | "--help" | "help" => {
            print!("{}", cli::help_text(tty));
            return 0;
        }
        "-v" | "--version" => {
            println!("{}", cli::version_text());
            return 0;
        }
        "uninstall" => {
            let app = App::production(quiet);
            return openibox::commands::uninstall::run(&app, &parsed.rest);
        }
        "doctor" => {
            if !which("instabox") {
                println!("  {}", ui::dim("note: instabox not found in PATH", tty));
            }
            let app = App::production(quiet);
            return openibox::commands::doctor::run(&app);
        }
        _ => {}
    }

    if !quiet && tty {
        print!("\x1b[2J\x1b[H");
        let _ = std::io::stdout().flush();
    }

    if !which("instabox") {
        println!(
            "  {} required tool not found: {}",
            ui::red("✗", tty),
            ui::bold("instabox", tty)
        );
        println!("    please install instabox CLI first.");
        return 1;
    }

    let mut app = App::production(quiet);
    if cli::is_mutating(&parsed.cmd) {
        match FileLock::acquire(&app.paths.lock_file, Duration::from_secs(300)) {
            Ok(_lock) => openibox::dispatch::dispatch(&mut app, &parsed.cmd, &parsed.rest),
            Err(e) => {
                println!("  {} {}", ui::red("error:", tty), e);
                1
            }
        }
    } else {
        openibox::dispatch::dispatch(&mut app, &parsed.cmd, &parsed.rest)
    }
}

fn main() {
    std::process::exit(real_main());
}
