//! Bounded, tab-addressed projection for pane chrome.

use helm_api::{BreadcrumbItem, FindResultsInfo, ListingKind, PaneChromeSnapshot, VPathRepr};
use helm_vfs::{ProviderKind as VfsProviderKind, VPath};

use crate::dispatch::{to_api_sort_direction, to_api_sort_key};
use crate::error::{CoreError, Result};
use crate::provider_identity::{longest_prefix_location, provider_identity};
use crate::LocationKind;

use super::{TabId, Workspace};

impl Workspace {
    /// Project path/provider/sort/filter chrome for exactly `tab`.
    ///
    /// The result is bounded by logical path depth and never reads listing
    /// rows or totals. Addressing a background tab neither activates it nor
    /// changes pane state. Provider refinement reads only an existing drive
    /// snapshot; it never probes or refreshes locations.
    ///
    /// # Errors
    ///
    /// [`CoreError::UnknownTab`] when `tab` is not open in this workspace, or
    /// the existing typed VFS error when the tab's logical path no longer has
    /// a serving mount.
    pub fn pane_chrome(&self, tab: TabId) -> Result<PaneChromeSnapshot> {
        let tab = self.find_tab(tab).ok_or(CoreError::UnknownTab(tab.get()))?;
        let path = tab.file()?.path().clone();
        let (sort_key, sort_direction) = tab.file()?.session().sort();
        let filter = tab.file()?.session().filter();

        // Find-results overlay: report the mode plus the query summary a
        // frontend needs for the badge. `path`/`breadcrumbs` stay the tab's
        // real directory — the listing underneath the overlay — and a stale
        // overlay (session gone) degrades to `Directory` until the next
        // `ListWindow` clears it.
        let find_session = if tab.file()?.find_view().is_some() {
            self.find_session()
        } else {
            None
        };
        let listing_kind = if find_session.is_some() {
            ListingKind::FindResults
        } else {
            ListingKind::Directory
        };
        let find_results = find_session.map(|session| {
            let summary = session.summary();
            // Every submitted root, as the dialog's own rows use them; a
            // session started without `find.start` criteria has just its
            // one walk root.
            let roots: Vec<String> = session
                .submitted()
                .map(|submitted| {
                    submitted
                        .roots
                        .iter()
                        .map(|root| root.path.text.clone())
                        .collect()
                })
                .filter(|roots: &Vec<String>| !roots.is_empty())
                .unwrap_or_else(|| vec![summary.root.clone()]);
            FindResultsInfo {
                root: summary.root.clone(),
                roots,
                pattern: summary.pattern.clone(),
                total: session.query_window(0, 0).total,
            }
        });

        // `provider_kind_at` releases the mount-table lock before returning.
        // Location mapping and label refinement therefore run lock-free with
        // respect to VFS routing.
        let base_kind = self.mounts.provider_kind_at(&path)?;
        let locations = match base_kind {
            VfsProviderKind::Local => self.cached_drive_locations(),
            VfsProviderKind::Sftp => self.remote_locations.values().cloned().collect(),
            _ => Vec::new(),
        };
        let provider = provider_identity(base_kind, &path, &locations);
        let breadcrumb_location = longest_prefix_location(&locations, &path, |_| true)
            .filter(|location| {
                matches!(location.kind, LocationKind::Network | LocationKind::Remote)
            })
            .and_then(|location| {
                VPath::from_os_path(&location.root)
                    .ok()
                    .map(|root| (location.label.as_str(), root))
            });

        Ok(PaneChromeSnapshot {
            path: VPathRepr::from(path.display()),
            breadcrumbs: breadcrumbs(
                &path,
                breadcrumb_location
                    .as_ref()
                    .map(|(label, root)| (*label, root)),
            ),
            provider_kind: provider.kind,
            provider_label: provider.label,
            capacity: provider.capacity,
            sort_key: to_api_sort_key(sort_key),
            sort_direction: to_api_sort_direction(sort_direction),
            filter,
            listing_kind,
            find_results,
        })
    }
}

fn breadcrumbs(path: &VPath, location: Option<(&str, &VPath)>) -> Vec<BreadcrumbItem> {
    let mut items = Vec::with_capacity(path.segments().len() + 1);
    let first_child_depth = match location {
        Some((label, root)) => {
            items.push(BreadcrumbItem {
                label: label.to_owned(),
                target: VPathRepr::from(root.display()),
            });
            root.segments().len() + 1
        }
        None => {
            items.push(BreadcrumbItem {
                label: "/".to_owned(),
                target: VPathRepr::from(VPath::root().display()),
            });
            1
        }
    };

    for depth in first_child_depth..=path.segments().len() {
        let target = VPath::from_segments(path.segments()[..depth].to_vec());
        items.push(BreadcrumbItem {
            label: path.segments()[depth - 1].display(),
            target: VPathRepr::from(target.display()),
        });
    }
    items
}
