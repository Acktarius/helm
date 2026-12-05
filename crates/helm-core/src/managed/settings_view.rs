use helm_api::{ManagedSettingSource, ManagedSettingValue, ManagedSettingsSnapshot};
use serde_json::{json, Value};

use super::config::{BUILTIN, DEFAULT_MAX_DAYS, LOCAL, PORTABLE};
use super::{ConfigView, ManagedError, ManagedStore};

impl ManagedStore {
    pub(crate) fn settings_snapshot(&self) -> Result<ManagedSettingsSnapshot, ManagedError> {
        let ConfigView {
            documents,
            effective,
        } = self.config()?;
        let user = ManagedSettingSource::User {
            path: self.dir.join(PORTABLE),
        };
        let machine = ManagedSettingSource::Machine {
            path: self.dir.join(LOCAL),
        };
        let default = ManagedSettingSource::Default;
        let mut values = Vec::new();
        let mut add = |key: String,
                       description_id: &str,
                       value,
                       default_value,
                       source: &ManagedSettingSource| {
            values.push(ManagedSettingValue {
                key,
                description_id: description_id.into(),
                value,
                default_value,
                source: source.clone(),
            });
        };
        let user_value = |is_set| if is_set { &user } else { &default };
        let machine_value = |is_set| if is_set { &machine } else { &default };
        add(
            "policy.max_retain_days".into(),
            "policy.max_retain_days",
            json!(effective.max_retain_days),
            Some(json!(DEFAULT_MAX_DAYS)),
            user_value(effective.max_retain_days != DEFAULT_MAX_DAYS),
        );
        add(
            "policy.never_touch".into(),
            "policy.never_touch",
            json!(documents.portable.policy.never_touch),
            Some(json!([])),
            user_value(!documents.portable.policy.never_touch.is_empty()),
        );
        add(
            "local.policy.never_touch".into(),
            "policy.never_touch",
            json!(documents.local.policy.never_touch),
            Some(json!([])),
            machine_value(!documents.local.policy.never_touch.is_empty()),
        );
        add(
            "profiles".into(),
            "profiles",
            json!(effective.profiles),
            Some(json!([])),
            user_value(!effective.profiles.is_empty()),
        );
        for (key, value) in [
            ("sessions.root", &effective.sessions.root),
            ("sessions.caches", &effective.sessions.caches),
            ("sessions.scratch", &effective.sessions.scratch),
        ] {
            add(
                key.into(),
                key,
                json!(value),
                Some(Value::Null),
                user_value(value.is_some()),
            );
        }
        for root in &effective.roots {
            add(
                format!("root.{}.id", root.id),
                "root.id",
                json!(root.id),
                None,
                &user,
            );
            add(
                format!("root.{}.mode", root.id),
                "root.mode",
                json!(root.mode),
                Some(json!(helm_api::ManagedRootMode::Observe)),
                &user,
            );
            add(
                format!("root.{}.quarantine_days", root.id),
                "root.<id>.quarantine_days",
                json!(root.quarantine_days),
                Some(Value::Null),
                user_value(root.quarantine_days.is_some()),
            );
            add(
                format!("paths.{}", root.id),
                "paths.<id>",
                json!(root.path),
                Some(Value::Null),
                machine_value(root.path.is_some()),
            );
        }
        for (id, days) in &effective.kinds {
            let default_value = BUILTIN
                .iter()
                .find(|(kind, _)| id == kind)
                .map(|(_, days)| json!(days));
            let overridden = documents.portable.kind.iter().any(|kind| kind.id == *id);
            add(
                format!("kind.{id}.retain_days"),
                "kind.retain_days",
                json!(days),
                default_value,
                user_value(overridden),
            );
        }
        Ok(ManagedSettingsSnapshot {
            descriptions: super::describe::api_settings(),
            values,
            tools: super::profiles::profile_info(effective, None),
        })
    }
}
