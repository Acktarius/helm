use super::{text_key, Action, KeyCode, KeyEvent, KeyEventKind};
use helm_api::{StorageAction as Op, StorageReport, StorageRequest};

#[derive(Default, Debug, Clone)]
pub(super) struct Storage {
    current: Option<StorageReport>,
    request: Option<StorageRequest>,
    preview: Option<StorageRequest>,
    folder: String,
    size: String,
    editing: bool,
    size_focus: bool,
    automatic: bool,
    manual: bool,
    page: usize,
    refreshed: Option<std::time::Instant>,
}

impl Storage {
    pub fn refresh_due(&mut self) -> Option<Action> {
        if self.editing
            || self.preview.is_some()
            || self.request.is_some()
            || self.current.as_ref()?.total > 0
        {
            return None;
        }
        (self.refreshed?.elapsed().as_secs() >= 30).then(|| self.status())
    }
    pub fn status(&mut self) -> Action {
        self.send(StorageRequest::default())
    }
    fn send(&mut self, req: StorageRequest) -> Action {
        self.request = Some(req.clone());
        Action::Storage(req)
    }
    pub fn report(&mut self, report: StorageReport) {
        let Some(mut req) = self.request.take() else {
            return;
        };
        if req.dry_run {
            req.plan = report.plan.clone();
            req.yes = true;
            req.dry_run = false;
            self.preview = Some(req);
        } else {
            self.preview = None;
            self.editing = !report.enabled;
            self.size = "15G".into();
            self.folder.clear();
            self.automatic = report.automatic;
            self.manual = report.enabled && !report.scheduled_requested;
            self.page = req.offset;
        }
        self.current = Some(report);
        self.refreshed = Some(std::time::Instant::now());
    }
    pub fn handle(&mut self, event: KeyEvent) -> Option<Action> {
        if event.kind != KeyEventKind::Press {
            return None;
        }
        if let Some(req) = self.request.as_ref() {
            if req.action == Op::Clean && req.yes && event.code == KeyCode::Char('c') {
                return Some(self.send(StorageRequest {
                    action: Op::Cancel,
                    yes: true,
                    ..Default::default()
                }));
            }
            return None;
        }
        if let Some(req) = self.preview.as_ref() {
            if event.code == KeyCode::Enter
                && (req.action != Op::Clean || self.current.as_ref()?.estimated > 0)
            {
                let pending = self.preview.take()?;
                return Some(self.send(pending));
            }
            return None;
        }
        let mut req = StorageRequest {
            limit: 3,
            ..Default::default()
        };
        if self.editing {
            match event.code {
                KeyCode::Tab => self.size_focus = !self.size_focus,
                KeyCode::F(2) if !self.manual => self.automatic = !self.automatic,
                KeyCode::F(3) => {
                    self.manual = !self.manual;
                    self.automatic = false;
                }
                KeyCode::Enter => {
                    req.action = Op::Configure;
                    req.dry_run = true;
                    req.watch.push(self.folder.clone().into());
                    req.keep_free = self.size.clone();
                    req.manual = self.manual;
                    req.automatic = self.automatic;
                    return Some(self.send(req));
                }
                _ => {
                    text_key(
                        if self.size_focus {
                            &mut self.size
                        } else {
                            &mut self.folder
                        },
                        &mut false,
                        event,
                    );
                }
            }
            return None;
        }
        req.action = match event.code {
            KeyCode::Char('a') => {
                self.editing = true;
                return None;
            }
            KeyCode::Char('r') => Op::Scan,
            KeyCode::Char('f') => Op::Clean,
            KeyCode::Char('d') => Op::Disable,
            KeyCode::Char('p') => Op::Repair,
            KeyCode::Char('c') => Op::Cancel,
            KeyCode::PageUp => {
                req.offset = self.page.saturating_sub(3);
                Op::Scan
            }
            KeyCode::PageDown if self.page + 3 < self.current.as_ref()?.total => {
                req.offset = self.page + 3;
                Op::Scan
            }
            KeyCode::Enter => Op::Status,
            _ => return None,
        };
        req.dry_run = !matches!(req.action, Op::Status | Op::Scan);
        Some(self.send(req))
    }
    pub fn failed(&mut self) {
        self.request = None;
        self.preview = None;
        self.refreshed = Some(std::time::Instant::now());
    }
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec!["Developer Storage · Protect free space without moving files.".into()];
        if self.request.is_some() {
            lines.push(
                if self
                    .request
                    .as_ref()
                    .is_some_and(|r| r.action == Op::Clean && r.yes)
                {
                    "Removing reviewed files. Press C to stop after the current batch."
                } else {
                    "Checking storage…"
                }
                .into(),
            );
            return lines;
        }
        let Some(r) = &self.current else { return lines };
        if self.editing && self.preview.is_none() {
            lines.push(format!(
                "{} Monitor folder: {}",
                if self.size_focus { " " } else { ">" },
                self.folder
            ));
            lines.push(format!(
                "{} Keep free: {}",
                if self.size_focus { ">" } else { " " },
                self.size
            ));
            lines.push(
                if self.manual {
                    "Manual checks only"
                } else {
                    "Check every five minutes"
                }
                .into(),
            );
            lines.push(
                if self.automatic {
                    "Permanently remove idle build files and expired disposable sessions"
                } else {
                    "Monitor only"
                }
                .into(),
            );
            return lines;
        }
        lines.push(r.health.clone());
        let bytes = |n: u64| format!("{:.2} GiB", n as f64 / 1073741824.);
        for d in &r.drives {
            lines.push(format!(
                "{} free · keep {} · {} reserved · {} short",
                d.free.map(bytes).unwrap_or_else(|| "unknown".into()),
                bytes(d.reserve),
                bytes(d.reserved),
                bytes(d.shortfall)
            ));
            lines.extend(d.folders.iter().map(|p| p.display().to_string()));
        }
        if let Some(t) = r.last_check {
            lines.push(format!(
                "Last check {t} · last recovery {}",
                r.last_recovered.map(bytes).unwrap_or_else(|| "none".into())
            ));
        }
        if r.total > 0 || r.incomplete {
            lines.push(format!(
                "{} items · {} pending · {} eligible{}",
                r.total,
                r.pending_count,
                bytes(r.estimated),
                if r.incomplete { " · partial" } else { "" }
            ));
            for i in &r.items {
                lines.push(format!("{} · {}", i.kind, i.path.display()));
                lines.push(i.reason.clone());
            }
        }
        if r.removed > 0 {
            lines.push(format!(
                "{} removed · {} observed gain",
                r.removed,
                bytes(r.recovered)
            ));
        }
        lines.extend(r.notes.iter().cloned());
        if let Some(req) = &self.preview {
            lines.insert(
                1,
                match req.action {
                    Op::Clean => "Permanently delete eligible output on this page? No undo.",
                    Op::Configure if req.automatic => {
                        "Enable automatic permanent cleanup in all listed folders?"
                    }
                    Op::Configure => "Enable monitoring only? No automatic deletion.",
                    Op::Disable => "Turn off protection and keep existing files?",
                    Op::Repair => "Restore five-minute scheduling?",
                    _ => "Stop ongoing cleanup after the current batch?",
                }
                .into(),
            );
        }
        lines
    }
    pub fn footer(&self) -> &'static str {
        if self.request.is_some() {
            return "Working…  Esc Back";
        }
        if self.preview.is_some() {
            "Enter Confirm  Esc Cancel"
        } else if self.editing {
            "Tab Field  F2 Auto cleanup  F3 Manual  Enter Review  Esc Back"
        } else {
            "A Add  R Review  F Free space now  P Repair  C Cancel  D Disable  Enter Refresh"
        }
    }
}
