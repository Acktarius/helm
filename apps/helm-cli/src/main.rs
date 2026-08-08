//! Binary entry for `helm-cli`.

fn main() {
    if let Err(err) = helm_cli::run_main() {
        eprintln!("{err}");
        std::process::exit(err.exit_code());
    }
}
