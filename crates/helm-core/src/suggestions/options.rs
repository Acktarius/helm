//! What a workspace needs to attach the suggestions store.

use std::sync::Arc;
use std::time::Duration;

use crate::clock::Clock;

use super::day::UtcDaySource;
use super::roots::SuggestionRoots;
use super::schedule::SuggestionTimings;
use super::trace::TraceSink;
use super::writer::SuggestionSettingsProbe;
use super::DEFAULT_FOLDER_SUGGESTIONS;

/// Settings answer used until task 6.1 reads `settings.toml`.
///
/// [`production_suggestions_probe`] is the process default: effective only
/// when session recents are on and the compiled gate default is on. Both
/// include flags stay false.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedSuggestionsProbe {
    effective: bool,
    network: bool,
    removable: bool,
}

impl FixedSuggestionsProbe {
    pub fn new(effective: bool, network: bool, removable: bool) -> Self {
        Self {
            effective,
            network,
            removable,
        }
    }
}

impl SuggestionSettingsProbe for FixedSuggestionsProbe {
    fn suggestions_effective(&self) -> bool {
        self.effective
    }

    fn include_network(&self) -> bool {
        self.network
    }

    fn include_removable(&self) -> bool {
        self.removable
    }
}

/// The probe a frontend attaches before settings exist for the four fields.
pub fn production_suggestions_probe(record_recent_folders: bool) -> FixedSuggestionsProbe {
    FixedSuggestionsProbe::new(
        record_recent_folders && DEFAULT_FOLDER_SUGGESTIONS,
        false,
        false,
    )
}

/// Store path plus the injected clock, calendar, roots, and optional trace.
pub struct SuggestionsAttachOptions<P> {
    pub probe: P,
    pub day: Arc<dyn UtcDaySource>,
    pub clock: Arc<dyn Clock>,
    pub trace: Option<TraceSink>,
    pub roots: SuggestionRoots,
    /// How often the workspace thread wakes. `None` starts no thread, which
    /// is what tests use so they can drive `poll_folder_work` and flush by
    /// hand. Every frontend passes [`super::SUGGESTIONS_BACKGROUND_TICK`]:
    /// CLI task 8.1, desktop task 9.1, and TUI task 10.1.
    pub background_tick: Option<Duration>,
    /// Debounce, force-after, and re-check. Production uses
    /// [`SuggestionTimings::default`].
    pub timings: SuggestionTimings,
}
