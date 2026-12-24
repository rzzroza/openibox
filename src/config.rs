use crate::fsutil::atomic_write;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 1;

pub const DEFAULT_SLOTS: [(&str, &str); 3] = [
    ("acc1", "openibox-1"),
    ("acc2", "openibox-2"),
    ("acc3", "openibox-3"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Custom,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Custom => "custom",
        }
    }
    pub fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("custom") {
            Mode::Custom
        } else {
            Mode::Auto
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slot {
    pub box_name: String,
    pub account: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub version: u32,
    pub active: String,
    pub mode: Mode,
    pub custom_url: String,
    /// Manual `openibox off` flag; guard must not auto-resume/switch while set.
    pub paused: bool,
    pub slots: BTreeMap<String, Slot>,
    /// Unknown keys preserved across load/save so manual edits are not lost.
    pub extra: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub env_file: PathBuf,
    pub backup_file: PathBuf,
    pub state_dir: PathBuf,
    pub lock_file: PathBuf,
    pub guard_state: PathBuf,
    pub guard_log: PathBuf,
}

impl Paths {
    pub fn new(config_dir: PathBuf, state_dir: PathBuf) -> Self {
        Paths {
            env_file: config_dir.join("ibox.env"),
            backup_file: config_dir.join("9router-backup.tgz"),
            lock_file: state_dir.join("openibox.lock"),
            guard_state: state_dir.join("guard-state.json"),
            guard_log: state_dir.join("guard.log"),
            config_dir,
            state_dir,
        }
    }

    pub fn from_env() -> Self {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let config_dir = env::var_os("OPENIBOX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config").join("openibox"));
        let state_dir = env::var_os("OPENIBOX_STATE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local").join("state").join("openibox"));
        Paths::new(config_dir, state_dir)
    }
}

impl Config {
    pub fn new() -> Self {
        let mut cfg = Config {
            version: CONFIG_VERSION,
            active: String::new(),
            mode: Mode::Auto,
            custom_url: String::new(),
            paused: false,
            slots: BTreeMap::new(),
            extra: BTreeMap::new(),
        };
        cfg.seed_defaults();
        cfg
    }

    pub fn seed_defaults(&mut self) {
        for (slot, box_name) in DEFAULT_SLOTS {
            self.slots.entry(slot.to_string()).or_insert_with(|| Slot {
                box_name: box_name.to_string(),
                account: String::new(),
                key: String::new(),
            });
        }
    }

    pub fn load(path: &Path) -> Self {
        let text = fs::read_to_string(path).unwrap_or_default();
        let mut raw: Vec<(String, String)> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || !line.contains('=') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            raw.push((
                k.replace("__", "_").trim().to_string(),
                v.trim().to_string(),
            ));
        }
        let has_key_entry = raw.iter().any(|(k, _)| k.ends_with("_KEY"));
        let mut cfg = Config {
            version: CONFIG_VERSION,
            active: String::new(),
            mode: Mode::Auto,
            custom_url: String::new(),
            paused: false,
            slots: BTreeMap::new(),
            extra: BTreeMap::new(),
        };
        for (k, v) in &raw {
            match k.as_str() {
                "ACTIVE" => cfg.active = v.clone(),
                "MODE" => cfg.mode = Mode::parse(v),
                "CUSTOM_URL" => cfg.custom_url = v.clone(),
                "PAUSED" => {
                    cfg.paused =
                        matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
                }
                "CONFIG_VERSION" => {
                    if let Ok(n) = v.parse::<u32>() {
                        cfg.version = n;
                    }
                }
                _ => {
                    let is_slot_key =
                        k.ends_with("_KEY") || k.ends_with("_BOX") || k.ends_with("_ACCOUNT");
                    if !is_slot_key {
                        cfg.extra.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        if !has_key_entry {
            cfg.seed_defaults();
            return cfg;
        }
        // Only slots that have a *_KEY entry exist (mirrors original slots()).
        for (k, v) in &raw {
            if let Some(prefix) = k.strip_suffix("_KEY") {
                let id = prefix.to_ascii_lowercase();
                cfg.slots.entry(id).or_default().key = v.clone();
            }
        }
        for (k, v) in &raw {
            if let Some(prefix) = k.strip_suffix("_BOX") {
                let id = prefix.to_ascii_lowercase();
                if let Some(slot) = cfg.slots.get_mut(&id) {
                    slot.box_name = v.clone();
                }
            } else if let Some(prefix) = k.strip_suffix("_ACCOUNT") {
                let id = prefix.to_ascii_lowercase();
                if let Some(slot) = cfg.slots.get_mut(&id) {
                    slot.account = v.clone();
                }
            }
        }
        cfg
    }

    pub fn save(&self, paths: &Paths) -> std::io::Result<()> {
        let mut lines = vec![
            "# openibox config".to_string(),
            format!("CONFIG_VERSION={}", CONFIG_VERSION),
            format!("ACTIVE={}", self.active),
            format!("MODE={}", self.mode.as_str()),
            format!("CUSTOM_URL={}", self.custom_url),
            format!("PAUSED={}", if self.paused { 1 } else { 0 }),
        ];
        for id in self.slot_order() {
            let slot = &self.slots[&id];
            let prefix = id.to_ascii_uppercase();
            lines.push(format!("{}_BOX={}", prefix, slot.box_name));
            lines.push(format!("{}_ACCOUNT={}", prefix, slot.account));
            lines.push(format!("{}_KEY={}", prefix, slot.key));
        }
        for (k, v) in &self.extra {
            lines.push(format!("{}={}", k, v));
        }
        let content = lines.join("\n") + "\n";
        if paths.env_file.exists() {
            if let Ok(prev) = fs::read(&paths.env_file) {
                let bak = paths.config_dir.join("ibox.env.bak");
                let _ = atomic_write(&bak, &prev, 0o600);
            }
        }
        atomic_write(&paths.env_file, content.as_bytes(), 0o600)
    }

    pub fn slot_order(&self) -> Vec<String> {
        let mut out: Vec<String> = DEFAULT_SLOTS
            .iter()
            .map(|(s, _)| s.to_string())
            .filter(|s| self.slots.contains_key(s))
            .collect();
        let mut extras: Vec<String> = self
            .slots
            .keys()
            .filter(|s| !DEFAULT_SLOTS.iter().any(|(d, _)| d == s))
            .cloned()
            .collect();
        extras.sort();
        out.extend(extras);
        out
    }

    pub fn keyed_slots(&self) -> Vec<String> {
        self.slot_order()
            .into_iter()
            .filter(|s| {
                self.slots
                    .get(s)
                    .map(|sl| !sl.key.is_empty())
                    .unwrap_or(false)
            })
            .collect()
    }

    pub fn find_slot(&self, target: &str) -> Option<String> {
        let t = target.trim().to_ascii_lowercase();
        if t.is_empty() {
            return None;
        }
        for id in self.slot_order() {
            let slot = &self.slots[&id];
            if t == id.to_ascii_lowercase()
                || t == slot.account.to_ascii_lowercase()
                || t == slot.box_name.to_ascii_lowercase()
            {
                return Some(id);
            }
        }
        for id in self.slot_order() {
            let slot = &self.slots[&id];
            let acc = slot.account.to_ascii_lowercase();
            if !acc.is_empty() && acc.contains(&t) {
                return Some(id);
            }
        }
        None
    }

    /// First slot without a key (defaults first), or a fresh `accN` slot id.
    pub fn next_free_slot(&self) -> String {
        for (slot, _) in DEFAULT_SLOTS {
            let empty = self
                .slots
                .get(slot)
                .map(|s| s.key.is_empty())
                .unwrap_or(true);
            if empty {
                return slot.to_string();
            }
        }
        let mut n = 4usize;
        loop {
            let id = format!("acc{}", n);
            if self
                .slots
                .get(&id)
                .map(|s| s.key.is_empty())
                .unwrap_or(true)
            {
                return id;
            }
            n += 1;
        }
    }

    pub fn ensure_slot(&mut self, id: &str) -> &mut Slot {
        let default_box = DEFAULT_SLOTS
            .iter()
            .find(|(s, _)| *s == id)
            .map(|(_, b)| b.to_string())
            .unwrap_or_else(|| format!("openibox-{}", id.trim_start_matches("acc")));
        self.slots.entry(id.to_string()).or_insert_with(|| Slot {
            box_name: default_box,
            account: String::new(),
            key: String::new(),
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}
