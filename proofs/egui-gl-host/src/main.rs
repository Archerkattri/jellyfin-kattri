//! Desktop entry point for Jetfin.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "android"))]
include!("host.rs");

#[cfg(target_os = "android")]
fn main() {}
