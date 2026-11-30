//! Helm TUI — ratatui over the headless core.

use std::io::{self, stdout, Stdout};
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use helm_tui::{App, ShellError, ShellState};

type TuiTerminal = Terminal<CrosstermBackend<Stdout>>;

fn main() {
    if let Some(code) = helm_core::run_pdf_worker_if_requested() {
        std::process::exit(code);
    }
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_dir().unwrap_or_else(|err| {
                eprintln!("helm-tui: no working directory: {err}");
                std::process::exit(1);
            })
        });

    match ShellState::open(&root) {
        Ok(state) => {
            if let Err(err) = run_tui(state) {
                eprintln!("helm-tui: {err}");
                std::process::exit(1);
            }
        }
        Err(ShellError::Startup(message)) => {
            eprintln!("helm-tui: {message}");
            std::process::exit(1);
        }
    }
}

fn run_tui(state: ShellState) -> io::Result<()> {
    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;

    let mut terminal = setup_terminal()?;
    let events = state.subscribe();
    let result = run_loop(&mut terminal, App::new(state), events);

    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;

    result
}

fn setup_terminal() -> io::Result<TuiTerminal> {
    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;
    Ok(terminal)
}

fn run_loop(
    terminal: &mut TuiTerminal,
    mut app: App,
    events: helm_core::EventSubscription,
) -> io::Result<()> {
    loop {
        app.handle_events(
            events
                .drain()
                .into_iter()
                .filter_map(helm_core::to_api_event),
        );
        app.render(terminal)?;

        if app.should_quit {
            break;
        }

        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    app.handle_key(key);
                }
                Event::Resize(width, height) => app.handle_resize(width, height),
                _ => {}
            }
        }
    }
    Ok(())
}
