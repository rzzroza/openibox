use crate::ui;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub quiet: bool,
    pub cmd: String,
    pub rest: Vec<String>,
}

pub fn parse_args(raw: Vec<String>) -> Parsed {
    let mut quiet = false;
    let mut args = Vec::new();
    for a in raw {
        if a == "--quiet" || a == "-q" {
            quiet = true;
        } else {
            args.push(a);
        }
    }
    if args.is_empty() {
        Parsed {
            quiet,
            cmd: "status".to_string(),
            rest: Vec::new(),
        }
    } else {
        let cmd = args[0].to_ascii_lowercase();
        Parsed {
            quiet,
            cmd,
            rest: args[1..].to_vec(),
        }
    }
}

pub fn is_mutating(cmd: &str) -> bool {
    matches!(
        cmd,
        "key"
            | "on"
            | "start"
            | "off"
            | "stop"
            | "pause"
            | "suspend"
            | "guard"
            | "connect"
            | "switch"
            | "fallback"
            | "restore"
            | "remove"
            | "delete"
            | "rm"
            | "logout"
            | "repair"
            | "enable"
    )
}

pub fn help_text(tty: bool) -> String {
    ui::print_help(tty)
}

pub fn version_text() -> String {
    format!("openibox v{}", crate::VERSION)
}
