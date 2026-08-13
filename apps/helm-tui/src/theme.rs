use helm_api::ThemeChoice;
use ratatui::style::{Color, Modifier, Style};

/// Did the terminal advertise 24-bit colour? The `COLORTERM` convention
/// (`truecolor` / `24bit`) is the only widely honoured signal; absent or
/// anything else means "assume not" — the named-colour mapping below renders
/// correctly everywhere, RGB sequences do not.
fn truecolor_advertised() -> bool {
    std::env::var("COLORTERM").is_ok_and(|value| {
        let value = value.to_ascii_lowercase();
        value.contains("truecolor") || value.contains("24bit")
    })
}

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
        Self::from_choice_with_truecolor(choice, truecolor_advertised())
    }

    /// Theme resolution with the terminal's truecolor capability made
    /// explicit, so both branches are testable without touching the
    /// process environment.
    pub(crate) fn from_choice_with_truecolor(choice: ThemeChoice, truecolor: bool) -> Self {
        match choice {
            ThemeChoice::System => {
                Self::new(Color::Reset, Color::Reset, Color::DarkGray, Color::Cyan)
            }
            ThemeChoice::Dark => Self::new(Color::White, Color::Black, Color::Gray, Color::Cyan),
            ThemeChoice::Light => {
                Self::new(Color::Black, Color::White, Color::DarkGray, Color::Blue)
            }
            ThemeChoice::NightHelm if truecolor => Self::night_helm_mk2(),
            ThemeChoice::NightHelm => {
                Self::new(Color::Gray, Color::Black, Color::Blue, Color::LightBlue)
            }
        }
    }

    /// Night Helm Mk II on a truecolor terminal (ADR-0072): the identity's
    /// own navy/brass values, converted from the desktop's OKLCH tokens
    /// (`design/identity/candidates.mjs`, `night-helm-mk2`/dark) to sRGB.
    /// Only reached when the terminal advertised 24-bit colour — everything
    /// else keeps the named-colour mapping in `from_choice_with_truecolor`,
    /// so no terminal is ever sent RGB sequences it did not claim to
    /// support.
    fn night_helm_mk2() -> Self {
        let base = Style::default()
            .fg(Color::Rgb(229, 234, 242)) // --text-primary
            .bg(Color::Rgb(15, 28, 47)); // --surface-base
        let accent = Color::Rgb(231, 186, 84); // --accent (brass)
        Self {
            surface: base,
            border: base.fg(Color::Rgb(39, 57, 82)), // --border-subtle
            active_border: base.fg(accent).add_modifier(Modifier::BOLD),
            primary: base,
            muted: base.fg(Color::Rgb(153, 166, 184)), // --text-secondary
            directory: base
                .fg(Color::Rgb(122, 205, 247))
                .add_modifier(Modifier::BOLD), // --entry-dir
            symlink: base.fg(Color::Rgb(122, 215, 209)), // --entry-symlink
            cursor: base.add_modifier(Modifier::REVERSED),
            selection: base
                .fg(Color::Rgb(242, 245, 251)) // --selection-text
                .bg(Color::Rgb(63, 98, 162)) // --selection-bg
                .add_modifier(Modifier::BOLD),
            warning: base
                .fg(Color::Rgb(245, 208, 115))
                .add_modifier(Modifier::BOLD), // --cursor-outline amber
            failure: base
                .fg(Color::Rgb(249, 119, 112))
                .add_modifier(Modifier::BOLD), // --danger
            success: base.fg(Color::Green),
            progress: base.fg(accent),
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
    fn night_helm_renders_identity_rgb_only_on_truecolor_terminals() {
        // Truecolor advertised: the Mk II navy/brass identity (ADR-0072).
        let mk2 = TuiTheme::from_choice_with_truecolor(ThemeChoice::NightHelm, true);
        assert_eq!(mk2.surface.bg, Some(Color::Rgb(15, 28, 47)), "navy surface");
        assert_eq!(
            mk2.active_border.fg,
            Some(Color::Rgb(231, 186, 84)),
            "brass accent"
        );
        assert_eq!(
            mk2.directory.fg,
            Some(Color::Rgb(122, 205, 247)),
            "sky directories"
        );
        assert!(mk2.cursor.add_modifier.contains(Modifier::REVERSED));

        // No advertisement: byte-identical to the pre-existing named mapping.
        let fallback = TuiTheme::from_choice_with_truecolor(ThemeChoice::NightHelm, false);
        assert_eq!(fallback.surface.fg, Some(Color::Gray));
        assert_eq!(fallback.surface.bg, Some(Color::Black));
        assert_eq!(fallback.border.fg, Some(Color::Blue));
        assert_eq!(fallback.active_border.fg, Some(Color::LightBlue));

        // Other themes ignore the capability entirely.
        for choice in [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light] {
            assert_eq!(
                TuiTheme::from_choice_with_truecolor(choice, true),
                TuiTheme::from_choice_with_truecolor(choice, false),
                "only night-helm carries a truecolor variant"
            );
        }
    }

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
