//! Binary entry for `helm-desktop`.
//!
//! Deliberately thin: everything testable lives in the library, because a
//! `main` cannot be driven from a test.

// Release builds on Windows detach from the console; debug builds keep it so
// `eprintln!` diagnostics (the WebKitGTK notice, startup failures) stay
// visible while developing.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if let Some(code) = helm_platform::shell_menu::run_worker_if_requested() {
        std::process::exit(code);
    }
    if let Some(code) = helm_core::run_pdf_worker_if_requested() {
        std::process::exit(code);
    }
    // One optional positional: the directory to open. Not `clap` — a shell
    // that grows a command-line surface is a CLI, and Helm already has one.
    let root = std::env::args_os().nth(1).map(std::path::PathBuf::from);

    if let Err(err) = helm_desktop::run(root) {
        eprintln!("helm-desktop: {err}");
        std::process::exit(1);
    }
}
