#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod core;
mod i18n;
mod model;
mod platform;
mod store;
#[cfg(test)]
mod tests;

fn main() {}
