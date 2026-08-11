//! Bounded, tab-addressed projection for pane chrome.

use helm_api::{BreadcrumbItem, PaneChromeSnapshot, VPathRepr};
use helm_vfs::{ProviderKind as VfsProviderKind, VPath};

use crate::dispatch::{to_api_sort_direction, to_api_sort_key};
use crate::error::{CoreError, Result};
use crate::provider_identity::provider_identity;

use super::{TabId, Workspace};

impl Workspace {
    /// Project path/provider/sort/filter chrome for exactly `tab`.
    ///
    /// The result is bounded by logical path depth and never reads listing
    /// rows or totals. Addressing a background tab neither activates it nor
    /// changes pane state. Provider refinement reads only the existing drive
    /// cache (`list_locations(false)`); it never requests a refresh.
    ///
    /// # Errors
    ///
    /// [`CoreError::UnknownTab`] when `tab` is not open in this workspace, or
    /// the existing typed VFS error when the tab's logical path no longer has
    /// a serving mount.
    pub fn pane_chrome(&self, tab: TabId) -> Result<PaneChromeSnapshot> {
        let tab = self.find_tab(tab).ok_or(CoreError::UnknownTab(tab.get()))?;
        let path = tab.path().clone();
        let (sort_key, sort_direction) = tab.session().sort();
        let filter = tab.session().filter();

        // `provider_kind_at` releases the mount-table lock before returning.
        // Location mapping and label refinement therefore run lock-free with
        // respect to VFS routing.
        let base_kind = self.mounts.provider_kind_at(&path)?;
        let locations = if base_kind == VfsProviderKind::Local {
            self.list_locations(false)
        } else {
            Vec::new()
        };
        let provider = provider_identity(base_kind, &path, &locations);

        Ok(PaneChromeSnapshot {
            path: VPathRepr::from(path.display()),
            breadcrumbs: breadcrumbs(&path),
            provider_kind: provider.kind,
            provider_label: provider.label,
            sort_key: to_api_sort_key(sort_key),
            sort_direction: to_api_sort_direction(sort_direction),
            filter,
        })
    }
}

fn breadcrumbs(path: &VPath) -> Vec<BreadcrumbItem> {
    let mut items = Vec::with_capacity(path.segments().len() + 1);
    items.push(BreadcrumbItem {
        label: "/".to_owned(),
        target: VPathRepr::from(VPath::root().display()),
    });

    for depth in 1..=path.segments().len() {
        let target = VPath::from_segments(path.segments()[..depth].to_vec());
        items.push(BreadcrumbItem {
            label: path.segments()[depth - 1].display(),
            target: VPathRepr::from(target.display()),
        });
    }
    items
}
