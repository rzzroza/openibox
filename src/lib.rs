//! openibox — pure-Rust CLI to run 9router on Instabox sandboxes.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod accounts;
pub mod app;
pub mod cli;
pub mod commands;
pub mod config;
pub mod dispatch;
pub mod fsutil;
pub mod guard;
pub mod health;
pub mod instabox;
pub mod lock;
pub mod opencode;
pub mod runtime;
pub mod ui;
