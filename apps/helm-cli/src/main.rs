//! Binary entry for `helm-cli`.

fn main() {
    if let Some(code) = helm_core::run_pdf_worker_if_requested() {
        std::process::exit(code);
    }
    match helm_cli::run_main() {
        Ok(0) => {}
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!(
                "{}",
                helm_platform::native_names::display_path_text(&err.to_string())
            );
            std::process::exit(err.exit_code());
        }
    }
}
