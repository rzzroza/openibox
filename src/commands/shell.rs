use crate::app::App;
use crate::ui;
use std::io::{self, Write};
use std::process::Command;

pub fn run(app: &App) -> i32 {
    let tty = app.tty;
    println!(
        "\n{} {}",
        ui::bold("openibox", tty),
        ui::dim("interactive shell (type exit to quit)", tty)
    );
    loop {
        print!("  {} ", ui::bold("❯", tty));
        let _ = io::stdout().flush();
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => {
                println!();
                break;
            }
            Ok(_) => {}
        }
        let line = line.trim();
        if line.is_empty() || line == "exit" {
            break;
        }
        match shell_words::split(line) {
            Ok(tokens) => {
                let _ = Command::new(&app.exe).args(&tokens).status();
            }
            Err(e) => println!("  {} {}", ui::red("error:", tty), e),
        }
    }
    0
}
