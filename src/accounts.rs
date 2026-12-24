use crate::config::Config;
use crate::health::{HealthClient, UpstreamStatus};
use crate::instabox::{state_of, url_of, Instabox, ProcessInstabox};
use crate::ui;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountCheck {
    pub slot: String,
    pub acc: String,
    pub box_name: String,
    pub mark: String,
    pub dot: String,
    pub state_plain: String,
    pub state_colored: String,
    pub url: String,
    pub healthy: bool,
    pub running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoctorLevel {
    Ok,
    Bad,
    Info,
}

pub fn check_account(
    ib: &dyn Instabox,
    health: &HealthClient,
    cfg: &Config,
    slot: &str,
    tty: bool,
) -> AccountCheck {
    let s = cfg.slots.get(slot);
    let acc = s
        .map(|x| {
            if x.account.is_empty() {
                slot.to_string()
            } else {
                x.account.clone()
            }
        })
        .unwrap_or_else(|| slot.to_string());
    let box_name = s.map(|x| x.box_name.clone()).unwrap_or_default();
    let key = s.map(|x| x.key.clone()).unwrap_or_default();
    let mark = if slot == cfg.active {
        format!("  {}", ui::bold("active", tty))
    } else {
        String::new()
    };
    let mut res = AccountCheck {
        slot: slot.to_string(),
        acc,
        box_name,
        mark,
        dot: String::new(),
        state_plain: String::new(),
        state_colored: String::new(),
        url: String::new(),
        healthy: false,
        running: false,
    };
    if key.is_empty() {
        res.dot = ui::red("○", tty);
        res.state_plain = "no key".to_string();
        res.state_colored = ui::red("no key", tty);
        return res;
    }
    if cfg.paused && slot == cfg.active {
        res.dot = ui::bold("○", tty);
        res.state_plain = "off".to_string();
        res.state_colored = ui::bold("off", tty);
        return res;
    }
    let st = state_of(ib, cfg, slot);
    match st.as_str() {
        "running" => {
            res.running = true;
            res.url = url_of(ib, cfg, slot);
            if res.url.is_empty() {
                res.healthy = false;
                res.dot = ui::green("●", tty);
                res.state_plain = "on".to_string();
                res.state_colored = ui::green("on", tty);
            } else {
                let tunnel_ok = health.tunnel_healthy(&res.url);
                let upstream = health.upstream_status(&res.url);
                res.healthy = tunnel_ok && upstream == UpstreamStatus::Healthy;
                if upstream == UpstreamStatus::Limit {
                    res.dot = ui::red("●", tty);
                    res.state_plain = "limit".to_string();
                    res.state_colored = ui::red("limit", tty);
                } else {
                    res.dot = ui::green("●", tty);
                    res.state_plain = "on".to_string();
                    res.state_colored = ui::green("on", tty);
                }
            }
        }
        "paused" | "suspended" | "stopped" => {
            res.dot = ui::bold("○", tty);
            res.state_plain = "pause".to_string();
            res.state_colored = ui::bold("pause", tty);
        }
        "limit" => {
            res.dot = ui::red("●", tty);
            res.state_plain = "limit".to_string();
            res.state_colored = ui::red("limit", tty);
        }
        "no box" => {
            res.dot = ui::dim("○", tty);
            res.state_plain = "no box".to_string();
            res.state_colored = ui::dim("no box", tty);
        }
        other => {
            res.dot = ui::dim("○", tty);
            res.state_plain = other.to_string();
            res.state_colored = ui::dim(other, tty);
        }
    }
    res
}

pub fn parallel_checks(cfg: &Config, health: &HealthClient, tty: bool) -> Vec<AccountCheck> {
    let slots = cfg.slot_order();
    let mut results = Vec::new();
    let workers = slots.len().clamp(1, 8);
    for chunk in slots.chunks(workers) {
        let mut handles = Vec::new();
        for slot in chunk {
            let cfg = cfg.clone();
            let health = health.clone();
            let slot = slot.clone();
            handles.push(std::thread::spawn(move || {
                check_account(&ProcessInstabox, &health, &cfg, &slot, tty)
            }));
        }
        for h in handles {
            if let Ok(r) = h.join() {
                results.push(r);
            }
        }
    }
    results
}

/// Classification for doctor uses the plain state so ANSI colors never affect it.
pub fn classify_account(c: &AccountCheck) -> DoctorLevel {
    match c.state_plain.as_str() {
        "no key" | "pause" | "off" | "paused" | "suspended" | "stopped" | "standby" => {
            DoctorLevel::Info
        }
        "limit" | "no box" => DoctorLevel::Bad,
        _ if c.running => {
            if c.healthy {
                DoctorLevel::Ok
            } else {
                DoctorLevel::Bad
            }
        }
        _ => DoctorLevel::Bad,
    }
}
