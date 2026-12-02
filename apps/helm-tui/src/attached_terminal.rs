use std::io::{self, stdout};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::{
    cursor::Show,
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use helm_platform::terminal::{
    run_attached, OsTerminalLauncher, TerminalCommand, TerminalError, TerminalLaunchOutcome,
    TerminalLauncher,
};

/// F9 still uses the normal external terminal. An interactive dock line uses
/// the console already owned by the TUI and waits for the child to return it.
#[derive(Default)]
pub(super) struct AttachedTerminal {
    redraw: AtomicBool,
}

impl AttachedTerminal {
    pub(super) fn take_redraw(&self) -> bool {
        self.redraw.swap(false, Ordering::Relaxed)
    }

    fn suspend(&self, cwd: &Path) -> Result<(), TerminalError> {
        self.redraw.store(true, Ordering::Relaxed);
        disable_raw_mode()
            .and_then(|()| execute!(stdout(), LeaveAlternateScreen, Show))
            .map_err(|error| screen_error(cwd, error))
    }

    fn resume(&self, cwd: &Path) -> Result<(), TerminalError> {
        let raw = enable_raw_mode();
        let screen = execute!(stdout(), EnterAlternateScreen);
        raw.and(screen).map_err(|error| screen_error(cwd, error))
    }
}

impl TerminalLauncher for AttachedTerminal {
    fn launch(&self, program: &Path, cwd: &Path) -> Result<(), TerminalError> {
        OsTerminalLauncher::new().launch(program, cwd)
    }

    fn launch_with_command(
        &self,
        _program: &Path,
        cwd: &Path,
        request: &TerminalCommand,
    ) -> Result<TerminalLaunchOutcome, TerminalError> {
        let run = self.suspend(cwd).and_then(|()| run_attached(cwd, request));
        self.resume(cwd)?;
        run.map(|()| TerminalLaunchOutcome::CommandPassed)
    }
}

fn screen_error(cwd: &Path, error: io::Error) -> TerminalError {
    TerminalError::Refused {
        cwd: cwd.display().to_string(),
        reason: format!("Cannot switch the TUI terminal mode: {error}"),
    }
}
