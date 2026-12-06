use helm_api::ManagedSettingDescription;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingDescription {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub allowed_values: &'static str,
    pub default: &'static str,
    pub risk_note: Option<&'static str>,
}

pub fn settings() -> Vec<SettingDescription> {
    [
        (
            "version",
            "Configuration format",
            "Tells Helm how to read each settings file.",
            "1",
            "1",
            None,
        ),
        (
            "policy.max_retain_days",
            "Maximum days to keep",
            "Limits how far a folder note can extend its type’s keep date.",
            "Positive whole days, at least as large as each type’s keep period",
            "90 days",
            None,
        ),
        (
            "policy.never_touch",
            "Always keep matching folders",
            "Protects folders with matching names when Helm plans cleanup.",
            "Whole folder names or patterns using * and ?, ignoring case",
            "No patterns",
            Some("Patterns in either settings file protect matching folders."),
        ),
        (
            "profiles",
            "Enabled tools",
            "Applies the selected tools' folder settings to new sessions in the listed order.",
            "Tool IDs from helm-cli managed profiles list",
            "No tools enabled",
            Some("Enabling a tool can change where it reads and writes files."),
        ),
        (
            "sessions.root",
            "Session folder location",
            "Creates each session's temporary folder in this location.",
            "ID of a managed location that can create folders, or unset",
            "Unset",
            None,
        ),
        (
            "sessions.caches",
            "Tool cache location",
            "Supplies the base folder for cache paths in enabled tool profiles.",
            "Managed location ID or unset",
            "Unset",
            Some("Changing the location can make a tool rebuild or redownload cached files."),
        ),
        (
            "sessions.scratch",
            "Tool scratch location",
            "Supplies the base folder for scratch paths in enabled tool profiles.",
            "Managed location ID or unset",
            "Unset",
            None,
        ),
        (
            "root.id",
            "Managed location name",
            "Gives a managed location the same name on each machine.",
            "Unique name of 1–64 ASCII letters, numbers, hyphens or underscores",
            "No managed locations",
            None,
        ),
        (
            "root.mode",
            "Use of this location",
            "Controls whether Helm watches existing folders or also creates folders here.",
            "observe (watch existing folders), allocate (create folders here)",
            "Choose when adding a location",
            None,
        ),
        (
            "paths.<id>",
            "Folder on this machine",
            "Sets which folder Helm uses for a managed location on this machine.",
            "Absolute path to an existing folder outside other managed locations, or unset",
            "Unset",
            None,
        ),
        (
            "root.<id>.kind",
            "Type at this location",
            "Chooses which folder notes the keep time for this location applies to.",
            "A configured folder type, or unset",
            "Use the type in each folder note",
            None,
        ),
        (
            "root.<id>.retain_days",
            "Keep for",
            "Sets how many days to keep folders of the chosen type here before they can be set aside.",
            "Positive whole days up to the policy limit, or unset to use the type default",
            "Use the type default",
            Some("The keep time only applies to folders with matching folder notes in this location."),
        ),
        (
            "root.<id>.quarantine_days",
            "Days to keep quarantined folders",
            "Sets how long a folder must stay in quarantine before it can be purged.",
            "Whole days including zero, or unset",
            "Unset (purge disabled)",
            Some("Zero lets you purge a folder as soon as it enters quarantine."),
        ),
        (
            "schedule.daily",
            "Check daily",
            "Installs a user-level daily task in your operating system’s scheduler to run Helm’s managed folder check without a background daemon.",
            "On or Off (managed via helm-cli managed schedule install|remove)",
            "Off",
            Some("Runs helm-cli managed run-scheduled once per day as your user; by default it writes a report and changes no files."),
        ),
        (
            "root.<id>.auto_quarantine",
            "Set aside expired folders automatically",
            "Moves expired folders from closed sessions in this location into quarantine during the daily check after every safety check passes.",
            "true or false",
            "Off",
            Some("During the daily check, Helm will move expired folders from closed sessions in this location into quarantine; open sessions stay untouched."),
        ),
        (
            "root.<id>.auto_purge",
            "Delete set-aside folders after N days",
            "Permanently deletes quarantined folders in this location during the daily check once they have stayed in quarantine for its keep period.",
            "true or false (requires root.<id>.quarantine_days)",
            "Off",
            Some("During the daily check, Helm will permanently delete quarantined folders in this location once they pass the quarantine keep period; deleted folders cannot be restored."),
        ),
        (
            "root.<id>.low_free_space_bytes",
            "Low free space warning",
            "Shows a warning in the daily report and at startup when the volume holding this location has less free space than this threshold.",
            "Positive byte size such as 10G, 500M, or bytes, or unset",
            "Unset (no warning)",
            None,
        ),
        (
            "kind.id",
            "Folder type name",
            "Names a type of folder with its own keep period.",
            "Unique name of 1–64 ASCII letters, numbers, hyphens or underscores",
            "tmp, scratch, worktree, evidence and cache",
            None,
        ),
        (
            "kind.retain_days",
            "Days to keep this type",
            "Sets how long a folder of this type is kept from the date in its folder note.",
            "Whole days up to the policy limit, or none for cache",
            "Temporary 1, Scratch 7, Worktree 14, Evidence 30, Cache has no expiry",
            None,
        ),
        (
            "pin.path",
            "Folder to keep forever",
            "Keeps a folder protected until you unpin it.",
            "Absolute path of a folder directly inside a managed location",
            "No pinned folders",
            Some("Unpinning removes this protection."),
        ),
        (
            "pin.identity",
            "Pinned folder identity",
            "Checks that a pin still names the same folder if something takes its place.",
            "Assigned by Helm where the filesystem provides it",
            "Set automatically when available",
            None,
        ),
    ]
    .into_iter()
    .map(
        |(id, label, description, allowed_values, default, risk_note)| SettingDescription {
            id,
            label,
            description,
            allowed_values,
            default,
            risk_note,
        },
    )
    .collect()
}

pub(super) fn api_settings() -> Vec<ManagedSettingDescription> {
    settings()
        .into_iter()
        .map(|setting| {
            let synonyms: &[&str] = match setting.id {
                "policy.max_retain_days" | "kind.retain_days" | "root.<id>.retain_days" => {
                    &["keep", "retention", "expiry", "age"]
                }
                "root.<id>.quarantine_days" => &["keep", "quarantine", "retention", "undo"],
                "schedule.daily" => &[
                    "schedule",
                    "daily",
                    "timer",
                    "cron",
                    "task scheduler",
                    "launchd",
                    "systemd",
                    "check",
                ],
                "root.<id>.auto_quarantine" => &[
                    "auto",
                    "automatic",
                    "quarantine",
                    "set aside",
                    "schedule",
                    "daily",
                ],
                "root.<id>.auto_purge" => &[
                    "auto",
                    "automatic",
                    "purge",
                    "delete",
                    "quarantine",
                    "schedule",
                    "daily",
                ],
                "root.<id>.low_free_space_bytes" => &[
                    "disk",
                    "free",
                    "space",
                    "low",
                    "warning",
                    "threshold",
                    "volume",
                ],
                "policy.never_touch" | "pin.path" => &["keep", "exclude", "protect"],
                "profiles" => &["tools", "profile", "enable"],
                "root.id" | "root.mode" | "paths.<id>" => &["folder", "location", "root"],
                "root.<id>.kind" => &["type", "kind", "location", "folder note"],
                _ => &[],
            };
            ManagedSettingDescription {
                id: setting.id.into(),
                label: setting.label.into(),
                description: setting.description.into(),
                allowed_values: setting.allowed_values.into(),
                default: setting.default.into(),
                risk_note: setting.risk_note.map(str::to_owned),
                synonyms: synonyms.iter().map(|word| (*word).to_owned()).collect(),
            }
        })
        .collect()
}
