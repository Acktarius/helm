## 1. Scheduler

- [ ] 1.1 Test and implement `print`, `install` and `remove` for Task Scheduler, launchd and systemd user timers with a fake writer; assert no overlap settings and user scope.

## 2. Unattended runs

- [ ] 2.1 Test that with defaults a scheduled run only writes the report.
- [ ] 2.2 Test `auto_quarantine` applies only to closed sessions and `auto_purge` only past `quarantine_days`.
- [ ] 2.3 Add the last-report query; update snapshots; startup notice in desktop and TUI.
- [ ] 2.4 Settings controls and `managed config` keys for the schedule and automatic options, with consequence text from the description records and confirmation when enabling; review against `docs/settings-ux.md`.

## 3. Product loop

- [ ] 3.1 Through `helm-cli`, run `managed run-scheduled` on a fixture with open and closed expired sessions under default and opted-in policy; assert the report and the resulting disk state.
- [ ] 3.2 Install and remove the task natively on Windows; record Linux and macOS as covered by unit tests unless run natively.
