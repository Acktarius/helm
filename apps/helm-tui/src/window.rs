//! Bounded listing window arithmetic for the TUI viewport.
//!
//! Ported from desktop's `panel/window.ts`: `len` depends on viewport size,
//! never on directory size (ADR-0002).

/// Rows fetched above and below the visible viewport.
pub const OVERSCAN_ROWS: u32 = 10;

/// Viewport geometry in terminal rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    /// Rows visible inside the pane body (below the path header).
    pub visible_rows: u32,
    /// First row index currently pinned at the top of the viewport.
    pub scroll_top: u64,
}

/// A bounded read in the shape of [`helm_api::Query::ListWindow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRequest {
    pub offset: u64,
    pub len: u32,
}

/// Rows needed to cover the viewport, plus one partial row at each edge.
pub fn visible_row_count(viewport: Viewport) -> u32 {
    if viewport.visible_rows == 0 {
        return 0;
    }
    viewport.visible_rows.saturating_add(1)
}

/// Window to request for the current scroll position.
pub fn window_for(viewport: Viewport, total: u64) -> WindowRequest {
    let visible = visible_row_count(viewport);
    let len = visible.saturating_add(OVERSCAN_ROWS.saturating_mul(2));

    if viewport.visible_rows == 0 || total == 0 {
        return WindowRequest { offset: 0, len };
    }

    let desired = viewport.scroll_top.saturating_sub(u64::from(OVERSCAN_ROWS));
    let max_offset = total.saturating_sub(u64::from(len));
    let offset = desired.min(max_offset);
    WindowRequest { offset, len }
}

/// Pin the scroll position so `cursor` stays inside the visible band.
pub fn scroll_to_show_cursor(cursor: u64, viewport: Viewport) -> u64 {
    let visible = u64::from(viewport.visible_rows.max(1));
    if cursor < viewport.scroll_top {
        cursor
    } else if cursor >= viewport.scroll_top.saturating_add(visible) {
        cursor.saturating_sub(visible.saturating_sub(1))
    } else {
        viewport.scroll_top
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_len_is_bounded_by_viewport_not_directory_size() {
        let viewport = Viewport {
            visible_rows: 20,
            scroll_top: 0,
        };
        let small = window_for(viewport, 5);
        let huge = window_for(viewport, 1_000_000);
        assert_eq!(small.len, huge.len);
    }

    #[test]
    fn scroll_follows_cursor_downward() {
        let viewport = Viewport {
            visible_rows: 10,
            scroll_top: 0,
        };
        assert_eq!(scroll_to_show_cursor(15, viewport), 6);
    }

    #[test]
    fn scroll_follows_cursor_upward() {
        let viewport = Viewport {
            visible_rows: 10,
            scroll_top: 20,
        };
        assert_eq!(scroll_to_show_cursor(5, viewport), 5);
    }
}
