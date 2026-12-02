//! Command Dock line semantics and captured output.

pub mod classify;
pub mod output;
pub mod quote;

fn is_powershell_single_quote(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2018}'..='\u{201b}')
}
