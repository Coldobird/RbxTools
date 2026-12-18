#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! RBX Tools' native desktop app: a GPUI window over the `rbx_core` backend.

mod assets;
mod icons;
mod paint;
mod paragraph;
mod paths;
mod single_instance;
mod theme;
mod ui;

fn main() {
    if let Some(code) = rbx_core::run_helper_from_args() {
        std::process::exit(code);
    }
    rbx_core::timings::anchor_process_start();
    rbx_core::timings::mark("app.run");
    let Some(_instance) = single_instance::acquire() else {
        return;
    };
    ui::run();
}
