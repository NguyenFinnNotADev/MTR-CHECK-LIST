#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod core;
mod gfx;
mod i18n;
mod model;
mod platform;
mod screens;
mod store;
#[cfg(test)]
mod tests;
mod theme;
mod ui;
mod win;

fn main() { if let Err(e) = win::run() { eprintln!("{e}"); std::process::exit(1); } }
