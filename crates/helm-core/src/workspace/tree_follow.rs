use helm_api::PaneRoute;
use helm_vfs::VPath;

use crate::folder_tree::{FolderTree, FollowTarget, TreeViewId, TreeViewStatus};
use crate::{Location, Workspace};

impl Workspace {
    /// Show a tree rooted in the route selected by its view identity.
    pub fn show_following_folder_tree(&mut self, view: TreeViewId) -> Option<&mut FolderTree> {
        let locations = self.folder_tree_locations();
        let target = self.tree_follow_target(view, &locations)?;
        let tree = self
            .folder_tree
            .get_or_insert_with(|| FolderTree::new(self.mounts.share(), self.clock.clone()));
        if tree.workspace_view_ids().next().is_none() {
            tree.set_job_cursor(
                self.engine
                    .as_deref()
                    .map_or(0, helm_ops::Engine::terminal_sequence_cursor),
            );
        }
        tree.set_locations(locations);
        tree.follow(view, target);
        Some(tree)
    }

    pub(super) fn sync_folder_tree_follow(&mut self) {
        let Some(tree) = self.folder_tree.as_ref() else {
            return;
        };
        if tree.view_ids().next().is_none() {
            if !tree.has_provider_workers() {
                self.folder_tree = None;
            }
            return;
        }
        let views: Vec<_> = tree.workspace_view_ids().collect();
        if views.is_empty() {
            return;
        }
        let locations = self.folder_tree_locations();
        let targets: Vec<_> = views
            .into_iter()
            .map(|id| (id, self.tree_follow_target(id, &locations)))
            .collect();
        if let Some(tree) = self.folder_tree.as_mut() {
            tree.set_locations(locations);
            for (id, target) in targets {
                if let Some(target) = target {
                    tree.follow(id, target);
                } else {
                    tree.hide_view(id);
                }
            }
        }
    }

    pub(super) fn reconcile_folder_tree(&mut self) {
        let Some(tree) = self.folder_tree.as_mut() else {
            return;
        };
        if tree.workspace_view_ids().next().is_none() {
            return;
        }
        tree.poll();
        for column in [&self.left, &self.right] {
            for tab in column.tabs() {
                if let Ok(file) = tab.file() {
                    tree.reconcile_pane_listing(file.path(), file.session());
                }
            }
        }
        if let Some(engine) = self.engine.as_deref() {
            tree.reconcile_jobs(engine);
        }
    }

    fn tree_follow_target(&self, id: TreeViewId, locations: &[Location]) -> Option<FollowTarget> {
        let (pane, tab) = match id {
            TreeViewId::Shared => {
                let side = self.active_side();
                (side, self.column(side).active())
            }
            TreeViewId::Side(side) => (side, self.column(side).active()),
            TreeViewId::Tab(tab) => (self.find_tab_side(tab)?, self.find_tab(tab)?),
        };
        let (path, status, show_hidden) = if let Ok(file) = tab.file() {
            (
                file.path().clone(),
                TreeViewStatus::Folder,
                file.session().show_hidden(),
            )
        } else if let PaneRoute::Unavailable { path, cause, .. } = tab.route() {
            (
                VPath::parse(path.as_str()).ok()?,
                TreeViewStatus::Unavailable(cause),
                false,
            )
        } else {
            (VPath::root(), TreeViewStatus::NoFolderTree, false)
        };
        let (root, label) = match self.mounts.provider_kind_at(&path) {
            Ok(kind) => Self::breadcrumb_origin(&path, &self.pane_chrome_locations(kind)),
            Err(_) => Self::breadcrumb_origin(&path, locations),
        };
        Some(FollowTarget {
            root,
            label,
            path,
            pane,
            tab: tab.id(),
            status,
            show_hidden,
            follows_workspace: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PaneSide;
    use helm_api::{
        FavoriteMutation, FavoritePlace, FavoritePlaceTarget, FavoriteRecord, HotlistGoArgs,
        PlaceOpenOutcome,
    };
    use helm_testkit::FakeVfs;
    use helm_vfs::{MountTable, ProviderKind};
    use std::sync::Arc;

    fn two_tabs() -> (Workspace, VPath, VPath) {
        let first = VPath::parse("/first").unwrap();
        let second = VPath::parse("/second").unwrap();
        let mut mounts = MountTable::new();
        mounts.mount(
            VPath::root(),
            Arc::new(
                FakeVfs::builder()
                    .dir("/first")
                    .dir("/second")
                    .build()
                    .with_kind(ProviderKind::Local),
            ),
        );
        let mut workspace = Workspace::new(mounts, first.clone(), first.clone()).unwrap();
        workspace.new_tab(PaneSide::Left).unwrap();
        workspace.navigate(PaneSide::Left, second.clone()).unwrap();
        workspace
            .show_following_folder_tree(TreeViewId::Shared)
            .unwrap();
        (workspace, first, second)
    }

    fn followed(workspace: &Workspace) -> &VPath {
        &workspace
            .folder_tree
            .as_ref()
            .unwrap()
            .view(TreeViewId::Shared)
            .unwrap()
            .followed
    }

    #[test]
    fn folder_tree_follows_tab_activation_and_cycling() {
        let (mut workspace, first, second) = two_tabs();
        let side = PaneSide::Left;
        assert_eq!(followed(&workspace), &second);
        workspace.next_tab(side).unwrap();
        assert_eq!(followed(&workspace), &first);
        workspace.prev_tab(side).unwrap();
        assert_eq!(followed(&workspace), &second);
        workspace.set_active_tab(side, 0).unwrap();
        assert_eq!(followed(&workspace), &first);
        let id = workspace.column(side).tabs()[1].id();
        workspace.activate_tab_by_id(id).unwrap();
        assert_eq!(followed(&workspace), &second);
    }

    fn open_pair(workspace: &mut Workspace, destination: &VPath) -> PlaceOpenOutcome {
        use crate::favorites::favorite_local_target;

        let directory = tempfile::tempdir().unwrap();
        let store = crate::FavoriteStore::at(directory.path().join("favorites.toml"));
        let right = workspace
            .column(PaneSide::Right)
            .active()
            .file()
            .unwrap()
            .path();
        let record = FavoriteRecord {
            place: FavoritePlace::Pair {
                left: FavoritePlaceTarget {
                    target: favorite_local_target(destination),
                    view: None,
                },
                right: FavoritePlaceTarget {
                    target: favorite_local_target(right),
                    view: None,
                },
            },
            ..FavoriteRecord::folder("", "Pair", favorite_local_target(destination))
        };
        let (_, mutation) = store
            .mutate(None, FavoriteMutation::Add { record })
            .unwrap();
        workspace.attach_hotlist_store(store).unwrap();
        workspace
            .open_pair_favorite(HotlistGoArgs {
                id: mutation.record_id,
                ..HotlistGoArgs::default()
            })
            .unwrap()
            .left
            .outcome
    }

    #[test]
    fn folder_tree_follows_place_and_new_tab_when_reusing_a_tab() {
        let (mut workspace, first, _) = two_tabs();
        let existing = workspace.column(PaneSide::Left).tabs()[0].id();
        assert_eq!(
            open_pair(&mut workspace, &first),
            PlaceOpenOutcome::Reused { tab: existing }
        );
        assert_eq!(followed(&workspace), &first);
    }

    #[test]
    fn folder_tree_follows_place_and_new_tab_when_undo_reactivates_a_tab() {
        let (mut workspace, first, second) = two_tabs();
        open_pair(&mut workspace, &first);
        workspace
            .show_following_folder_tree(TreeViewId::Shared)
            .unwrap();
        assert_eq!(followed(&workspace), &first);
        workspace.undo_place_open().unwrap();
        assert_eq!(followed(&workspace), &second);
    }

    #[test]
    fn folder_tree_follows_place_and_new_tab_when_appending_a_place() {
        let (mut workspace, first, second) = two_tabs();
        workspace.close_tab(PaneSide::Left, 0).unwrap();
        let PlaceOpenOutcome::Opened { tab } = open_pair(&mut workspace, &first) else {
            panic!("the place should open a new tab");
        };
        assert_eq!(followed(&workspace), &first);
        let view = TreeViewId::Tab(tab);
        workspace.show_following_folder_tree(view).unwrap();

        workspace.undo_place_open().unwrap();
        assert_eq!(followed(&workspace), &second);
        assert!(workspace.folder_tree.as_ref().unwrap().view(view).is_none());
    }

    #[test]
    fn folder_tree_follows_place_and_new_tab_when_duplicating_a_tab() {
        let (mut workspace, _, second) = two_tabs();
        let side = PaneSide::Left;
        let previous = workspace.column(side).active().id();
        workspace.new_tab(side).unwrap();
        let active = workspace.column(side).active().id();
        assert_ne!(active, previous);
        assert_eq!(followed(&workspace), &second);
        let tree = workspace.folder_tree.as_ref().unwrap();
        assert_eq!(tree.view(TreeViewId::Shared).unwrap().tab, active);
    }

    #[test]
    fn folder_tree_follows_remaining_tab_after_close_and_drops_closed_view() {
        let (mut workspace, first, second) = two_tabs();
        let side = PaneSide::Left;
        let index = workspace.column(side).active_index();
        let id = workspace.column(side).active().id();
        let view = TreeViewId::Tab(id);
        workspace.show_folder_tree_view(view, VPath::root(), second, side, id);
        workspace.close_tab(side, index).unwrap();

        let tree = workspace.folder_tree.as_ref().unwrap();
        assert_eq!(followed(&workspace), &first);
        assert!(tree.view(view).is_none());
    }
}
