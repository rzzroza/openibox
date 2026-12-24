use std::io::IsTerminal;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn color_enabled() -> bool {
    std::io::stdout().is_terminal()
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for n in chars.by_ref() {
                if n == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn dwidth(s: &str) -> usize {
    UnicodeWidthStr::width(strip_ansi(s).as_str())
}

/// Truncate to at most `max_width` visible terminal cells, preserving SGR
/// escape sequences and closing any active style with a reset.
pub fn truncate_visible(s: &str, max_width: usize) -> String {
    if dwidth(s) <= max_width {
        return s.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    let target = max_width.saturating_sub(1); // room for the ellipsis
    let mut out = String::new();
    let mut used = 0usize;
    let mut saw_escape = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            saw_escape = true;
            out.push(c);
            if let Some(bracket) = chars.next() {
                out.push(bracket);
            }
            for n in chars.by_ref() {
                out.push(n);
                if n == 'm' {
                    break;
                }
            }
            continue;
        }
        let w = UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > target {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    if saw_escape {
        out.push_str("\x1b[0m");
    }
    out
}

pub fn fit_visible(s: &str, width: usize) -> String {
    let w = dwidth(s);
    if w <= width {
        let mut out = s.to_string();
        out.push_str(&" ".repeat(width - w));
        out
    } else {
        truncate_visible(s, width)
    }
}

pub fn paint(code: &str, text: &str, tty: bool) -> String {
    if tty {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

pub fn dim(t: &str, tty: bool) -> String {
    paint("2", t, tty)
}
pub fn bold(t: &str, tty: bool) -> String {
    paint("1;37", t, tty)
}
pub fn green(t: &str, tty: bool) -> String {
    paint("32", t, tty)
}
pub fn red(t: &str, tty: bool) -> String {
    paint("31", t, tty)
}

pub fn term_width() -> usize {
    let mut cols = 0usize;
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0 {
            cols = ws.ws_col as usize;
        }
    }
    if cols == 0 {
        if let Ok(v) = std::env::var("COLUMNS") {
            if let Ok(n) = v.parse::<usize>() {
                cols = n;
            }
        }
    }
    if cols == 0 {
        cols = 80;
    }
    cols.saturating_sub(1).max(24)
}

/// Adaptive table row. `width` is the total terminal width budget.
pub fn row(dot: &str, acc: &str, box_name: &str, state: &str, mark: &str, width: usize) -> String {
    let dot_w = dwidth(dot);
    let mark_w = dwidth(mark);
    let overhead = 5 + dot_w + mark_w;
    let avail = width.saturating_sub(overhead).max(6);

    let mut acc_w = (avail * 45 / 100).max(4);
    let mut box_w = (avail * 20 / 100).max(4);
    let mut state_w = avail.saturating_sub(acc_w + box_w).max(4);
    while acc_w + box_w + state_w > avail {
        if acc_w >= box_w && acc_w > 4 {
            acc_w -= 1;
        } else if box_w > 4 {
            box_w -= 1;
        } else if state_w > 4 {
            state_w -= 1;
        } else {
            break;
        }
    }
    format!(
        "  {} {} {} {}{}",
        dot,
        fit_visible(acc, acc_w),
        fit_visible(box_name, box_w),
        fit_visible(state, state_w),
        mark
    )
}

pub fn banner(tty: bool) -> String {
    format!(
        "\n  {}{} {}\n",
        bold("open", tty),
        dim("ibox", tty),
        dim(&format!("v{}", crate::VERSION), tty)
    )
}

pub fn print_help(tty: bool) -> String {
    let mut s = String::new();
    s.push_str(&banner(tty));
    let rows = [
        (
            "key <token>",
            "Set up Instabox account (auto create/start/connect)",
        ),
        ("status", "Show boxes / active endpoint"),
        ("on", "Start active box (auto-fallback)"),
        ("off", "Pause the active box"),
        (
            "switch [account]",
            "Switch to next box, or to specific account",
        ),
        ("connect", "Connect active Instabox tunnel to Opencode"),
        (
            "connect <url>",
            "Use your own 9router URL (manual/custom mode)",
        ),
        ("connect auto", "Back to auto Instabox mode"),
        ("backup", "Backup 9router config from active box"),
        ("restore [account]", "Restore 9router config to a box"),
        ("remove <account>", "Remove account from openibox"),
        ("doctor", "Diagnose setup and connections"),
        ("repair", "Auto-fix tunnel/config/guard issues"),
        ("enable", "Set up guard persistence across reboot/login"),
        ("uninstall --yes", "Remove openibox CLI from terminal"),
        ("guard", "Auto-heal/switch when unhealthy or limited"),
        ("shell", "Interactive shell"),
    ];
    for (cmd, desc) in rows {
        s.push_str(&format!(
            "  {} {}\n",
            bold(&format!("{:<16}", cmd), tty),
            dim(desc, tty)
        ));
    }
    s.push_str(&format!(
        "\n  {}\n  {}\n  {}\n  {}\n",
        dim("Examples", tty),
        dim("  openibox key ibk_xxx", tty),
        dim("  openibox switch user@example.com", tty),
        dim("  openibox connect https://my-9router.example.com", tty)
    ));
    s
}
