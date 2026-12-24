use crate::config::{Config, Paths};
use crate::health::HealthClient;
use crate::instabox::{Instabox, ProcessInstabox};
use crate::opencode;
use crate::ui;
use std::path::PathBuf;
use std::time::Duration;

pub struct App {
    pub paths: Paths,
    pub cfg: Config,
    pub ib: Box<dyn Instabox>,
    pub health: HealthClient,
    pub tty: bool,
    pub quiet: bool,
    pub oc_paths: Vec<PathBuf>,
    pub exe: PathBuf,
    pub home: PathBuf,
}

impl App {
    pub fn production(quiet: bool) -> Self {
        let paths = Paths::from_env();
        let cfg = Config::load(&paths.env_file);
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("openibox"));
        App {
            paths,
            cfg,
            ib: Box::new(ProcessInstabox),
            health: HealthClient::new(),
            tty: ui::color_enabled(),
            quiet,
            oc_paths: opencode::default_paths(),
            exe,
            home,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        self.cfg
            .save(&self.paths)
            .map_err(|e| format!("failed to save config: {}", e))
    }
}

pub fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(default)
}

pub fn env_ms(name: &str, default_ms: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(default_ms)
}

pub fn sleep_ms(ms: u64) {
    if ms > 0 {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

pub fn now_hhmm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as libc::time_t;
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return "--:--".to_string();
        }
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

pub fn now_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as libc::time_t;
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return "0000-00-00 00:00:00".to_string();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}
