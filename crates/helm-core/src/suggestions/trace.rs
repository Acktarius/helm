//! Opt-in JSONL trace of eligible visits.
//!
//! Lines stay in memory until the suggestions store is flushed or a debounced
//! write lands. Navigation never opens the file. The product never reads it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{recorded_gate, SuggestionDay};

static NEXT_TRACE_SESSION: AtomicU64 = AtomicU64::new(1);

/// Where eligible visits are appended when a frontend opts in.
///
/// `None` on attach writes nothing. The file is created on flush, not during
/// navigation.
#[derive(Debug, Clone)]
pub struct TraceSink {
    path: PathBuf,
    limits: TraceLimits,
}

impl TraceSink {
    /// Caps from the compiled gate record.
    pub fn from_path(path: PathBuf) -> Self {
        Self::with_limits(path, TraceLimits::recorded())
    }

    /// Caps chosen by a test so the bound can be hit without a 64 MiB file.
    pub fn with_limits(path: PathBuf, limits: TraceLimits) -> Self {
        Self { path, limits }
    }

    pub fn limits(&self) -> TraceLimits {
        self.limits
    }

    pub(crate) fn into_log(self) -> TraceLog {
        TraceLog::open(self.path, self.limits)
    }
}

/// Line and byte caps. Production uses the gate record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceLimits {
    pub max_lines: u64,
    pub max_bytes: u64,
}

impl TraceLimits {
    fn recorded() -> Self {
        match recorded_gate() {
            Ok(gate) => Self {
                max_lines: gate.trace.max_lines,
                max_bytes: gate.trace.max_bytes,
            },
            Err(_) => Self {
                max_lines: 200_000,
                max_bytes: 67_108_864,
            },
        }
    }
}

/// How the queued navigation was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VisitOrigin {
    Jump,
    Adjacent,
    History,
}

impl VisitOrigin {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Jump => "jump",
            Self::Adjacent => "adjacent",
            Self::History => "history",
        }
    }
}

/// In-memory trace flushed with the suggestions store.
#[derive(Debug)]
pub(crate) struct TraceLog {
    path: PathBuf,
    limits: TraceLimits,
    lines: Vec<String>,
    bytes: u64,
    stopped: bool,
    next_seq: u64,
    session: u64,
}

impl TraceLog {
    pub(crate) fn open(path: PathBuf, limits: TraceLimits) -> Self {
        Self {
            path,
            limits,
            lines: Vec::new(),
            bytes: 0,
            stopped: false,
            next_seq: 1,
            session: NEXT_TRACE_SESSION.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub(crate) fn push(
        &mut self,
        day: &str,
        tab: u64,
        origin: VisitOrigin,
        favorite: bool,
        path: &str,
    ) {
        if self.stopped {
            return;
        }
        let line = format!(
            r#"{{"v":1,"seq":{seq},"day":{day},"session":{session},"tab":{tab},"origin":"{origin}","favorite":{favorite},"path":{path}}}"#,
            seq = self.next_seq,
            day = json_string(day),
            session = self.session,
            origin = origin.as_str(),
            favorite = if favorite { "true" } else { "false" },
            path = json_string(path),
        );
        let marker = marker_line();
        let line_bytes = bytes_of(&line);
        let marker_bytes = bytes_of(&marker);
        let next_lines = self.lines.len() as u64 + 2;
        let next_bytes = self
            .bytes
            .saturating_add(line_bytes)
            .saturating_add(marker_bytes);
        if next_lines > self.limits.max_lines || next_bytes > self.limits.max_bytes {
            self.lines.push(marker);
            self.bytes = self.bytes.saturating_add(marker_bytes);
            self.stopped = true;
            return;
        }
        self.lines.push(line);
        self.bytes = self.bytes.saturating_add(line_bytes);
        self.next_seq = self.next_seq.saturating_add(1);
    }

    /// Replace the trace file with the buffered lines. No lines means no file.
    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub(crate) fn write_file(&self) -> std::io::Result<()> {
        if self.lines.is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut text = self.lines.join("\n");
        text.push('\n');
        std::fs::write(&self.path, text)
    }
}

fn bytes_of(line: &str) -> u64 {
    u64::try_from(line.len())
        .unwrap_or(u64::MAX)
        .saturating_add(1)
}

fn marker_line() -> String {
    recorded_gate()
        .ok()
        .map(|gate| gate.trace.final_marker_line)
        .unwrap_or_else(|| r#"{"v":1,"end":"limit"}"#.to_owned())
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            control if control.is_control() => {
                out.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// `HELM_SUGGESTIONS_TRACE`, or the gate's env name when the record loads.
/// Empty and whitespace-only values are unset.
pub fn trace_path_from_env() -> Option<PathBuf> {
    let name = recorded_gate()
        .ok()
        .map(|gate| gate.trace.env)
        .unwrap_or_else(|| "HELM_SUGGESTIONS_TRACE".to_owned());
    trace_path_from_value(std::env::var(name).ok().as_deref())
}

/// The same rule as [`trace_path_from_env`] for a value the caller already read.
pub fn trace_path_from_value(value: Option<&str>) -> Option<PathBuf> {
    let value = value?.trim();
    if value.is_empty() {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

/// Format a UTC day number as `YYYY-MM-DD`. Unknown days become `0000-00-00`.
pub(crate) fn format_trace_day(day: i64) -> String {
    match SuggestionDay::from_utc_day(day) {
        Some(date) => format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
        None => "0000-00-00".to_owned(),
    }
}
