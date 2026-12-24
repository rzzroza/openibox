use openibox::ui::*;

#[test]
fn strip_ansi_removes_color_codes() {
    assert_eq!(strip_ansi("hello"), "hello");
    assert_eq!(strip_ansi("\x1b[32mgreen\x1b[0m"), "green");
    assert_eq!(strip_ansi("\x1b[1;37mbold white\x1b[0m"), "bold white");
    assert_eq!(strip_ansi(""), "");
}

#[test]
fn dwidth_handles_ansi_and_wide_chars() {
    assert_eq!(dwidth("hello"), 5);
    assert_eq!(dwidth("\x1b[32mhi\x1b[0m"), 2);
    assert_eq!(dwidth("\u{ff21}"), 2);
    assert_eq!(dwidth("a\x1b[31mb\x1b[0mc"), 3);
    assert_eq!(dwidth(""), 0);
}

#[test]
fn truncate_visible_is_ansi_safe_and_within_budget() {
    let colored = "\x1b[1;37mverylongaccountname@example.com\x1b[0m";
    let out = truncate_visible(colored, 12);
    assert!(dwidth(&out) <= 12, "width {} > 12: {:?}", dwidth(&out), out);
    assert!(strip_ansi(&out).ends_with('…'));
    assert!(out.ends_with("\x1b[0m"), "missing reset: {:?}", out);
    assert!(out.contains("\x1b[1;37m"));
    // every escape sequence must be well-formed
    let mut rest = out.as_str();
    while let Some(i) = rest.find('\x1b') {
        let tail = &rest[i..];
        assert!(tail.starts_with("\x1b["));
        let end = tail.find('m').expect("terminated escape");
        rest = &tail[end + 1..];
    }
}

#[test]
fn truncate_visible_leaves_short_text_alone() {
    assert_eq!(truncate_visible("short", 10), "short");
    assert_eq!(truncate_visible("abc", 3), "abc");
}

#[test]
fn row_stays_within_narrow_width_with_colors() {
    let dot = paint("32", "●", true);
    let acc = paint("1;37", "verylongaccountname@example.com", true);
    let box_name = paint("2", "openibox-1", true);
    let state = paint("32", "running", true);
    for width in [25usize, 40, 60] {
        let line = row(&dot, &acc, &box_name, &state, "", width);
        assert!(
            dwidth(&line) <= width,
            "width={} dwidth={} line={:?}",
            width,
            dwidth(&line),
            line
        );
        assert!(!line.contains("\x1b[") || line.ends_with("\x1b[0m") || line.contains("\x1b[0m"));
        // no unterminated ANSI sequence
        let mut rest = line.as_str();
        while let Some(i) = rest.find('\x1b') {
            let tail = &rest[i..];
            assert!(tail.starts_with("\x1b["));
            let end = tail.find('m').expect("terminated escape");
            rest = &tail[end + 1..];
        }
    }
}

#[test]
fn term_width_respects_columns_env_and_floor() {
    std::env::set_var("COLUMNS", "40");
    assert_eq!(term_width(), 39);
    std::env::set_var("COLUMNS", "25");
    assert_eq!(term_width(), 24);
    std::env::set_var("COLUMNS", "10");
    assert_eq!(term_width(), 24);
}
