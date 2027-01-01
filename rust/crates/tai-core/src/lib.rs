//! Tai core: usage tracking, storage and statistics. UI-agnostic; the Tauri app
//! (or any other front end) drives it through these modules.

mod ai_live;
pub mod ai_run;
pub mod app_merge;
pub mod app_names;
pub mod autostart;
pub mod background;
pub mod backup;
mod cat_add;
pub mod cat_icons;
pub mod cat_io;
pub mod cleared;
pub mod config;
pub mod db;
pub mod decide;
pub mod diag;
pub mod errcode;
pub mod export;
pub mod extend;
pub mod filter;
pub mod catalog;
pub mod chat;
pub mod mcp;
pub mod categories;
pub mod detail;
pub mod i18n;
pub mod icon_files;
pub mod insights;
pub mod ledger;
pub mod library;
pub mod legacy;
pub mod live;
pub mod live_paint;
pub mod live_panel;
pub mod live_place;
mod merge;
pub(crate) mod pending;
pub mod web_insights;
pub mod models;
pub mod overview;
mod proxy;
pub mod resort;
mod resort_apply;
mod resort_undo;
pub mod sort_log;
pub mod sort_news;
pub mod sorter;
pub mod reminders;
pub mod rules;
pub mod session;
pub mod site_share;
mod start_page;
pub mod storage;
pub mod store;
pub mod task_api;
pub mod timeline;
pub mod timeutil;
pub mod title_store;
pub mod titles;
pub mod tracker;
pub mod update;
pub mod update_get;
pub mod url;
pub(crate) mod usage_days;
pub mod web;
mod web_gate;
pub mod webserver;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod screens;
#[cfg(windows)]
pub mod win;
pub mod window_rules;

pub use config::Config;
pub use db::Db;
