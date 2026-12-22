#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! RBX Tools' native desktop app: a GPUI window over the `rbx_core` backend.

mod assets;
mod dialog;
mod icons;
mod model;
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
    // `--dump-loadshare <scene>` prints a LoadShare fixture, for the web UI to show the same.
    if let Some(scene) = std::env::args().skip_while(|arg| arg != "--dump-loadshare").nth(1) {
        let status = model::fixtures::loadshare(&scene).expect("unknown LoadShare scene");
        println!("{}", serde_json::to_string(&status).expect("the status serializes"));
        return;
    }
    // `--ui-test` opens the UI test view; each `--scene name=value` then sets
    // one of its simulated states, as its panel would.
    let args: Vec<String> = std::env::args().collect();
    let scenes = args.windows(2).filter(|pair| pair[0] == "--scene").filter_map(|pair| {
        let (name, value) = pair[1].split_once('=')?;
        Some((name.to_owned(), value.to_owned()))
    });
    let screenshot = args.windows(2).find(|pair| pair[0] == "--screenshot").map(|pair| std::path::PathBuf::from(&pair[1]));
    // Screenshots run beside the open app, and beside each other.
    let instance = if screenshot.is_none() { single_instance::acquire() } else { None };
    if screenshot.is_none() && instance.is_none() {
        return;
    }
    ui::run(args.iter().any(|arg| arg == "--ui-test"), scenes.collect(), screenshot);
}
