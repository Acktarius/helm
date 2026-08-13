use helm_api::ThemeChoice;
use ratatui::style::{Color, Modifier, Style};

/// Terminal-safe styles grouped by meaning rather than by widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TuiTheme {
    pub surface: Style,
    pub border: Style,
    pub active_border: Style,
    pub primary: Style,
    pub muted: Style,
    pub directory: Style,
    pub symlink: Style,
    pub cursor: Style,
    pub selection: Style,
    pub warning: Style,
    pub failure: Style,
    pub success: Style,
    pub progress: Style,
}

impl TuiTheme {
    pub(crate) fn from_choice(choice: ThemeChoice) -> Self {
        match choice {
            ThemeChoice::System => {
                Self::new(Color::Reset, Color::Reset, Color::DarkGray, Color::Cyan)
            }
            ThemeChoice::Dark => Self::new(Color::White, Color::Black, Color::Gray, Color::Cyan),
            ThemeChoice::Light => {
                Self::new(Color::Black, Color::White, Color::DarkGray, Color::Blue)
            }
            ThemeChoice::NightHelm => {
                Self::new(Color::Gray, Color::Black, Color::Blue, Color::LightBlue)
            }
        }
    }

    fn new(foreground: Color, background: Color, border: Color, accent: Color) -> Self {
        let base = Style::default().fg(foreground).bg(background);
        Self {
            surface: base,
            border: base.fg(border),
            active_border: base.fg(accent).add_modifier(Modifier::BOLD),
            primary: base,
            muted: base.fg(border).add_modifier(Modifier::DIM),
            directory: base.fg(accent).add_modifier(Modifier::BOLD),
            symlink: base.fg(Color::Magenta),
            cursor: base.add_modifier(Modifier::REVERSED),
            selection: base.fg(Color::Yellow).add_modifier(Modifier::BOLD),
            warning: base.fg(Color::Yellow).add_modifier(Modifier::BOLD),
            failure: base.fg(Color::Red).add_modifier(Modifier::BOLD),
            success: base.fg(Color::Green),
            progress: base.fg(Color::Cyan),
        }
    }
}

#[cfg(test)]
mod tests {
    use helm_api::ThemeChoice;
    use ratatui::style::{Color, Modifier};

    use super::TuiTheme;

    #[test]
    fn tui_theme_maps_every_wire_choice_to_semantic_roles() {
        let system = TuiTheme::from_choice(ThemeChoice::System);
        assert_eq!(system.surface.fg, Some(Color::Reset));
        assert_eq!(system.surface.bg, Some(Color::Reset));

        for choice in [
            ThemeChoice::Dark,
            ThemeChoice::Light,
            ThemeChoice::NightHelm,
        ] {
            let theme = TuiTheme::from_choice(choice);
            assert_ne!(theme.surface.fg, Some(Color::Reset));
            assert_ne!(theme.surface.bg, Some(Color::Reset));
            assert_ne!(theme.primary, theme.muted);
            assert_ne!(theme.directory, theme.selection);
            assert_ne!(theme.warning, theme.failure);
            assert_ne!(theme.success, theme.progress);
            assert!(theme.cursor.add_modifier.contains(Modifier::REVERSED));
            assert!(theme.selection.add_modifier.contains(Modifier::BOLD));
        }
    }
}
