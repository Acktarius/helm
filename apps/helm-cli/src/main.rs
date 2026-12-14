//! Binary entry for `helm-cli`.

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if let Some(code) = helm_platform::shell_menu::run_worker_if_requested() {
        std::process::exit(code);
    }
    helm_platform::shell::prevent_stdio_inheritance();
    if let Some(code) = helm_core::run_pdf_worker_if_requested() {
        std::process::exit(code);
    }
    match helm_cli::run_main() {
        Ok(0) => {}
        Ok(code) => std::process::exit(code),
        Err(helm_cli::CliError::Json(payload)) => {
            eprintln!("{payload}");
            std::process::exit(1);
        }
        Err(helm_cli::CliError::JsonApi { payload, exit_code }) => {
            eprintln!("{payload}");
            std::process::exit(exit_code);
        }
        Err(err) => {
            eprintln!(
                "{}",
                helm_platform::native_names::display_path_text(&err.to_string())
            );
            std::process::exit(err.exit_code());
        }
    }
}
