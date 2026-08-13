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

#[cfg(test)]
mod tests {
    use helm_api::PaneSide;
    use ratatui::layout::Rect;

    use super::{calculate_layout, ShellContent, ShellSurface};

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
}
