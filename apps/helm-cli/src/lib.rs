//! Helm headless CLI — tracer-bullet `ls` through api → core → FakeVfs.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use helm_api::{Query, VPathRepr, WindowResult};
use helm_core::list_window;
use helm_vfs::{VPath, VfsProvider};
use thiserror::Error;

/// Errors from CLI argument handling and the ls stack.
#[derive(Debug, Error)]
pub enum CliError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("fixture error: {0}")]
    Fixture(String),
    #[error("invalid path: {0}")]
    Path(String),
    #[error(transparent)]
    Core(#[from] helm_core::CoreError),
    #[error("{0}")]
    Msg(String),
}

/// Helm CLI.
#[derive(Debug, Parser)]
#[command(name = "helm-cli", about = "Helm headless CLI client")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

/// Top-level subcommands.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// List a bounded window of directory rows via the real core stack.
    Ls {
        /// VFS provider (`fake` requires the `dev-fixtures` feature).
        #[arg(long, default_value = "fake")]
        provider: String,
        /// Path to a FakeVfs TOML fixture (required for `--provider fake`).
        #[arg(long)]
        fixture: PathBuf,
        /// Window offset into the stable listing.
        #[arg(long, default_value_t = 0)]
        offset: u64,
        /// Maximum number of rows to return.
        #[arg(long, default_value_t = 50)]
        len: u32,
    },
}

/// Run the CLI with process args; write listing rows to stdout.
pub fn run_main() -> Result<(), CliError> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Ls {
            provider,
            fixture,
            offset,
            len,
        } => {
            let out = run_ls(&provider, &fixture, offset, len)?;
            print!("{out}");
            Ok(())
        }
    }
}

/// Dispatch `ls` for the given provider (library entry for tests and main).
pub fn run_ls(provider: &str, fixture: &Path, offset: u64, len: u32) -> Result<String, CliError> {
    match provider {
        #[cfg(feature = "dev-fixtures")]
        "fake" => run_ls_fake(fixture, offset, len),
        #[cfg(not(feature = "dev-fixtures"))]
        "fake" => Err(CliError::Msg(
            "`--provider fake` requires the `dev-fixtures` feature".into(),
        )),
        other => Err(CliError::Msg(format!("unknown provider `{other}`"))),
    }
}

/// Load `fixture` into [`FakeVfs`], dispatch [`Query::ListWindow`] through core, format rows.
#[cfg(feature = "dev-fixtures")]
pub fn run_ls_fake(fixture: &Path, offset: u64, len: u32) -> Result<String, CliError> {
    use helm_testkit::FakeVfs;

    let toml_src = std::fs::read_to_string(fixture)?;
    let vfs = FakeVfs::from_toml(&toml_src).map_err(|e| CliError::Fixture(e.to_string()))?;

    let query = Query::ListWindow {
        path: VPathRepr::from("/"),
        offset,
        len,
    };

    let window = dispatch_list_window(&vfs, query)?;
    Ok(format_window(&window))
}

#[cfg(not(feature = "dev-fixtures"))]
pub fn run_ls_fake(_fixture: &Path, _offset: u64, _len: u32) -> Result<String, CliError> {
    Err(CliError::Msg(
        "`run_ls_fake` requires the `dev-fixtures` feature".into(),
    ))
}

fn dispatch_list_window(
    provider: &dyn VfsProvider,
    query: Query,
) -> Result<WindowResult, CliError> {
    match query {
        Query::ListWindow { path, offset, len } => {
            let vpath = VPath::parse(path.as_str()).map_err(|e| CliError::Path(e.to_string()))?;
            Ok(list_window(provider, &vpath, offset, len)?)
        }
    }
}

fn format_window(window: &WindowResult) -> String {
    let mut out = String::new();
    for row in &window.rows {
        out.push_str(&row.name);
        out.push('\n');
    }
    out
}
