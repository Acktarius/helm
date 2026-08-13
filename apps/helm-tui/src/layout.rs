use helm_api::PaneSide;
use ratatui::layout::Rect;

const DUAL_PANE_MIN_WIDTH: u16 = 80;
const USEFUL_PANE_MIN_WIDTH: u16 = 24;
const SHELL_ROWS: u16 = 3;
const USEFUL_CONTENT_MIN_HEIGHT: u16 = 3;

/// Which shell surface owns the main content rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellSurface {
    Browse(PaneSide),
    /// Geometry reserved for task 5's full-screen jobs renderer.
    #[allow(dead_code)]
    Jobs,
}

/// Main content geometry. A minimum-size result deliberately has no pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellContent {
    Dual { left: Rect, right: Rect },
    Single { pane: Rect, side: PaneSide },
    Jobs { area: Rect },
    Minimum { area: Rect },
}

/// Non-overlapping rectangles for one draw pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShellLayout {
    pub content: ShellContent,
    pub quick_filter: Rect,
    pub progress: Rect,
    pub status: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum ViewerSurface {
    Full,
    Quick { active: PaneSide },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum ViewerContent {
    Full {
        view: Rect,
    },
    QuickWide {
        active_list: Rect,
        active: PaneSide,
        view: Rect,
    },
    QuickNarrow {
        view: Rect,
    },
    Minimum {
        area: Rect,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct ViewerLayout {
    pub content: ViewerContent,
    pub quick_filter: Rect,
    pub progress: Rect,
    pub status: Rect,
}

#[allow(dead_code)]
impl ViewerLayout {
    pub(crate) fn listing_areas(self) -> impl Iterator<Item = Rect> {
        let area = match self.content {
            ViewerContent::QuickWide { active_list, .. } => Some(active_list),
            ViewerContent::Full { .. }
            | ViewerContent::QuickNarrow { .. }
            | ViewerContent::Minimum { .. } => None,
        };
        area.into_iter()
    }

    pub(crate) fn view_area(self) -> Option<Rect> {
        match self.content {
            ViewerContent::Full { view }
            | ViewerContent::QuickWide { view, .. }
            | ViewerContent::QuickNarrow { view } => Some(view),
            ViewerContent::Minimum { .. } => None,
        }
    }
}

impl ShellLayout {
    /// Pane rectangles that may issue a listing-window query.
    pub(crate) fn listing_areas(self) -> impl Iterator<Item = Rect> {
        let areas = match self.content {
            ShellContent::Dual { left, right } => vec![left, right],
            ShellContent::Single { pane, .. } => vec![pane],
            ShellContent::Jobs { .. } | ShellContent::Minimum { .. } => Vec::new(),
        };
        areas.into_iter()
    }
}

pub(crate) fn calculate_layout(area: Rect, surface: ShellSurface) -> ShellLayout {
    let content_height = area.height.saturating_sub(SHELL_ROWS);
    if area.width < USEFUL_PANE_MIN_WIDTH || content_height < USEFUL_CONTENT_MIN_HEIGHT {
        return ShellLayout {
            content: ShellContent::Minimum { area },
            quick_filter: Rect::default(),
            progress: Rect::default(),
            status: Rect::default(),
        };
    }

    let content_area = Rect::new(area.x, area.y, area.width, content_height);
    let quick_filter = Rect::new(area.x, content_area.bottom(), area.width, 1);
    let progress = Rect::new(area.x, quick_filter.bottom(), area.width, 1);
    let status = Rect::new(area.x, progress.bottom(), area.width, 1);
    let content = match surface {
        ShellSurface::Jobs => ShellContent::Jobs { area: content_area },
        ShellSurface::Browse(active) if area.width < DUAL_PANE_MIN_WIDTH => ShellContent::Single {
            pane: content_area,
            side: active,
        },
        ShellSurface::Browse(_) => {
            let left_width = area.width / 2;
            ShellContent::Dual {
                left: Rect::new(area.x, area.y, left_width, content_height),
                right: Rect::new(
                    area.x + left_width,
                    area.y,
                    area.width - left_width,
                    content_height,
                ),
            }
        }
    };

    ShellLayout {
        content,
        quick_filter,
        progress,
        status,
    }
}

/// Geometry reserved for the viewer input/draw wiring in the next work groups.
#[allow(dead_code)]
pub(crate) fn calculate_viewer_layout(area: Rect, surface: ViewerSurface) -> ViewerLayout {
    let content_height = area.height.saturating_sub(SHELL_ROWS);
    if area.width < USEFUL_PANE_MIN_WIDTH || content_height < USEFUL_CONTENT_MIN_HEIGHT {
        return ViewerLayout {
            content: ViewerContent::Minimum { area },
            quick_filter: Rect::default(),
            progress: Rect::default(),
            status: Rect::default(),
        };
    }

    let content_area = Rect::new(area.x, area.y, area.width, content_height);
    let quick_filter = Rect::new(area.x, content_area.bottom(), area.width, 1);
    let progress = Rect::new(area.x, quick_filter.bottom(), area.width, 1);
    let status = Rect::new(area.x, progress.bottom(), area.width, 1);
    let content = match surface {
        ViewerSurface::Full => ViewerContent::Full { view: content_area },
        ViewerSurface::Quick { .. } if area.width < DUAL_PANE_MIN_WIDTH => {
            ViewerContent::QuickNarrow { view: content_area }
        }
        ViewerSurface::Quick { active } => {
            let left_width = area.width / 2;
            let left = Rect::new(area.x, area.y, left_width, content_height);
            let right = Rect::new(
                area.x + left_width,
                area.y,
                area.width - left_width,
                content_height,
            );
            let (active_list, view) = match active {
                PaneSide::Left => (left, right),
                PaneSide::Right => (right, left),
            };
            ViewerContent::QuickWide {
                active_list,
                active,
                view,
            }
        }
    };

    ViewerLayout {
        content,
        quick_filter,
        progress,
        status,
    }
}

#[cfg(test)]
mod tests {
    use helm_api::PaneSide;
    use ratatui::layout::Rect;

    use super::{
        calculate_layout, calculate_viewer_layout, ShellContent, ShellSurface, ViewerContent,
        ViewerSurface,
    };

    #[test]
    fn responsive_layout_covers_wide_narrow_jobs_and_minimum_surfaces() {
        for area in [Rect::new(0, 0, 80, 24), Rect::new(0, 0, 120, 36)] {
            let layout = calculate_layout(area, ShellSurface::Browse(PaneSide::Left));
            let ShellContent::Dual { left, right } = layout.content else {
                panic!("width {} must render both panes", area.width);
            };
            assert_eq!(left.width + right.width, area.width);
            assert_eq!(left.height, right.height);
            assert!(left.height > 2, "pane must have a nonzero inner viewport");
            assert_eq!(layout.quick_filter.y, left.bottom());
            assert_eq!(layout.progress.y, layout.quick_filter.bottom());
            assert_eq!(layout.status.y, layout.progress.bottom());
            assert_eq!(layout.status.bottom(), area.bottom());
        }

        let narrow = calculate_layout(
            Rect::new(0, 0, 60, 20),
            ShellSurface::Browse(PaneSide::Right),
        );
        assert_eq!(
            narrow.content,
            ShellContent::Single {
                pane: Rect::new(0, 0, 60, 17),
                side: PaneSide::Right,
            }
        );

        let jobs = calculate_layout(Rect::new(0, 0, 80, 24), ShellSurface::Jobs);
        assert_eq!(
            jobs.content,
            ShellContent::Jobs {
                area: Rect::new(0, 0, 80, 21),
            }
        );

        let minimum =
            calculate_layout(Rect::new(0, 0, 20, 5), ShellSurface::Browse(PaneSide::Left));
        assert_eq!(
            minimum.content,
            ShellContent::Minimum {
                area: Rect::new(0, 0, 20, 5),
            }
        );
        assert!(minimum.listing_areas().next().is_none());

        let too_short =
            calculate_layout(Rect::new(0, 0, 80, 5), ShellSurface::Browse(PaneSide::Left));
        assert!(matches!(too_short.content, ShellContent::Minimum { .. }));
        assert!(too_short.listing_areas().next().is_none());
    }

    #[test]
    fn viewer_geometry_covers_full_wide_and_narrow_presentations() {
        let wide_area = Rect::new(3, 2, 100, 30);
        let content_height = wide_area.height - 3;
        let full = calculate_viewer_layout(wide_area, ViewerSurface::Full);
        assert_eq!(
            full.content,
            ViewerContent::Full {
                view: Rect::new(wide_area.x, wide_area.y, wide_area.width, content_height),
            }
        );
        assert_eq!(full.view_area(), Some(Rect::new(3, 2, 100, content_height)));
        assert!(full.listing_areas().next().is_none());

        let wide_left = calculate_viewer_layout(
            wide_area,
            ViewerSurface::Quick {
                active: PaneSide::Left,
            },
        );
        let ViewerContent::QuickWide {
            active_list,
            active,
            view,
        } = wide_left.content
        else {
            panic!("wide quick view must retain one list and replace its inactive peer");
        };
        assert_eq!(active, PaneSide::Left);
        assert_eq!(
            active_list,
            Rect::new(3, 2, wide_area.width / 2, content_height)
        );
        assert_eq!(view.x, active_list.right());
        assert_eq!(active_list.width + view.width, wide_area.width);

        let wide_right = calculate_viewer_layout(
            wide_area,
            ViewerSurface::Quick {
                active: PaneSide::Right,
            },
        );
        let ViewerContent::QuickWide {
            active_list,
            active,
            view,
        } = wide_right.content
        else {
            panic!("wide quick view must retain one list and replace its inactive peer");
        };
        assert_eq!(active, PaneSide::Right);
        assert_eq!(view.x, wide_area.x);
        assert_eq!(active_list.x, view.right());

        let narrow_area = Rect::new(0, 0, wide_area.width - 21, 20);
        let narrow = calculate_viewer_layout(
            narrow_area,
            ViewerSurface::Quick {
                active: PaneSide::Right,
            },
        );
        assert_eq!(
            narrow.content,
            ViewerContent::QuickNarrow {
                view: Rect::new(0, 0, narrow_area.width, narrow_area.height - 3),
            }
        );
        assert!(narrow.listing_areas().next().is_none());
    }

    #[test]
    fn viewer_geometry_minimum_has_no_listing_or_view_query_area() {
        for area in [Rect::new(0, 0, 23, 20), Rect::new(0, 0, 80, 5)] {
            for surface in [
                ViewerSurface::Full,
                ViewerSurface::Quick {
                    active: PaneSide::Left,
                },
            ] {
                let layout = calculate_viewer_layout(area, surface);
                assert_eq!(layout.content, ViewerContent::Minimum { area });
                assert!(layout.listing_areas().next().is_none());
                assert_eq!(layout.view_area(), None);
            }
        }
    }
}
