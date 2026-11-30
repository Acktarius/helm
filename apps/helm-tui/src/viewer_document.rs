use helm_api::{
    DocumentPreview, MarkdownKind, MarkdownNode, Query, QueryResult, TableWindow, ViewTarget,
    ViewerDocumentKind, ViewerDocumentPreview,
};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

use crate::presentation;
use crate::viewer::ViewerOffsets;

pub(crate) fn is_rich(path: &str) -> bool {
    kind(path).is_some()
}

#[derive(Clone, Copy)]
enum DocumentKind {
    Markdown,
    Table,
}

fn kind(path: &str) -> Option<DocumentKind> {
    match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "md" | "markdown" => Some(DocumentKind::Markdown),
        "csv" | "tsv" => Some(DocumentKind::Table),
        _ => None,
    }
}

enum CachedPreview {
    Markdown(helm_api::MarkdownPreview),
    Table(TableWindow),
    RawText(String),
}

pub(crate) enum DocumentDisplay {
    Rendered(Vec<Line<'static>>),
    RawText(String),
}

impl DocumentDisplay {
    pub(crate) fn apply(self, raw_rows: &mut Vec<Line<'static>>) -> Option<String> {
        match self {
            Self::Rendered(rows) => {
                *raw_rows = rows;
                None
            }
            Self::RawText(reason) => Some(reason),
        }
    }
}

#[derive(Default)]
pub(crate) struct DocumentCache {
    answer: Option<(String, Query, CachedPreview)>,
}

impl DocumentCache {
    pub(crate) fn clear(&mut self) {
        self.answer = None;
    }

    pub(crate) fn shows_raw(&self, path: &str) -> bool {
        matches!(&self.answer, Some((cached_path, _, CachedPreview::RawText(_))) if cached_path == path)
    }

    pub(crate) fn lines(
        &mut self,
        path: &str,
        target: ViewTarget,
        offsets: ViewerOffsets,
        width: u16,
        rows: u16,
        query: impl FnOnce(Query) -> Result<QueryResult, helm_api::ApiError>,
    ) -> Option<DocumentDisplay> {
        let kind = kind(path)?;
        let request = match kind {
            DocumentKind::Markdown => Query::ViewerDocumentPreview {
                target,
                kind: ViewerDocumentKind::Markdown,
            },
            DocumentKind::Table => Query::ViewerTableWindow {
                target,
                row_offset: offsets.domain,
                row_len: u32::from(rows.saturating_sub(1).max(1)),
                column_offset: u32::try_from(offsets.horizontal).unwrap_or(u32::MAX),
                column_len: u32::from((width / 12).clamp(1, 8)),
            },
        };
        let matches = self
            .answer
            .as_ref()
            .is_some_and(|(cached_path, cached, _)| cached_path == path && cached == &request);
        if !matches {
            let answer = match (kind, query(request.clone())) {
                (
                    DocumentKind::Markdown,
                    Ok(QueryResult::ViewerDocumentPreview(ViewerDocumentPreview::Markdown(
                        DocumentPreview::Ready(markdown),
                    ))),
                ) => CachedPreview::Markdown(markdown),
                (
                    DocumentKind::Table,
                    Ok(QueryResult::ViewerTableWindow(DocumentPreview::Ready(window))),
                ) => CachedPreview::Table(window),
                (
                    DocumentKind::Markdown,
                    Ok(QueryResult::ViewerDocumentPreview(ViewerDocumentPreview::Markdown(
                        DocumentPreview::RawText(reason),
                    ))),
                )
                | (
                    DocumentKind::Table,
                    Ok(QueryResult::ViewerTableWindow(DocumentPreview::RawText(reason))),
                ) => CachedPreview::RawText(format!("Preview unavailable ({reason})")),
                (_, Err(error)) => CachedPreview::RawText(format!(
                    "Preview unavailable ({})",
                    presentation::escape(&error.reason)
                )),
                _ => CachedPreview::RawText(
                    "Preview unavailable (unexpected preview response)".into(),
                ),
            };
            self.answer = Some((path.into(), request, answer));
        }
        let (_, _, answer) = self.answer.as_ref()?;
        Some(match answer {
            CachedPreview::Markdown(markdown) => DocumentDisplay::Rendered(markdown_lines(
                &markdown.blocks,
                offsets,
                usize::from(width),
                usize::from(rows),
            )),
            CachedPreview::Table(window) if !window.exhausted && window.rows.is_empty() => {
                // Core advanced its read cursor but has not reached the requested rows.
                self.clear();
                DocumentDisplay::Rendered(vec![Line::from("Indexing table...")])
            }
            CachedPreview::Table(window) => {
                DocumentDisplay::Rendered(table_lines(window, usize::from(width)))
            }
            CachedPreview::RawText(reason) => DocumentDisplay::RawText(reason.clone()),
        })
    }
}

fn markdown_lines(
    blocks: &[MarkdownNode],
    offsets: ViewerOffsets,
    width: usize,
    rows: usize,
) -> Vec<Line<'static>> {
    blocks
        .iter()
        .flat_map(|node| {
            let mut text = String::new();
            write_markdown(node, &mut text);
            let style = if matches!(node.kind, MarkdownKind::Heading { .. }) {
                Style::default().add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            text.lines()
                .map(|line| (line.to_owned(), style))
                .collect::<Vec<_>>()
        })
        .skip(usize::try_from(offsets.domain).unwrap_or(usize::MAX))
        .take(rows)
        .map(|(line, style)| {
            let line = presentation::pan(
                &line,
                usize::try_from(offsets.horizontal).unwrap_or(usize::MAX),
            );
            Line::styled(presentation::clip(&line, width, ""), style)
        })
        .collect()
}

fn write_markdown(node: &MarkdownNode, output: &mut String) {
    match &node.kind {
        MarkdownKind::Text { text } | MarkdownKind::Code { text } => output.push_str(text),
        MarkdownKind::Break => output.push('\n'),
        MarkdownKind::Rule => output.push_str("----"),
        _ => {
            if matches!(node.kind, MarkdownKind::ListItem) {
                output.push_str("* ");
            }
            if matches!(node.kind, MarkdownKind::BlockQuote) {
                output.push_str("> ");
            }
            for child in &node.children {
                write_markdown(child, output);
            }
            match node.kind {
                MarkdownKind::ListItem | MarkdownKind::TableRow | MarkdownKind::TableHead => {
                    output.push('\n');
                }
                MarkdownKind::TableCell => output.push_str(" | "),
                _ => {}
            }
        }
    }
}

fn table_lines(window: &TableWindow, width: usize) -> Vec<Line<'static>> {
    let columns = window
        .rows
        .iter()
        .map(Vec::len)
        .chain(window.header.iter().map(Vec::len))
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return vec![Line::from("No rows in this table window")];
    }
    let cell_width = (width.saturating_sub((columns - 1) * 3) / columns).max(1);
    let format_row = |cells: &[String]| {
        let cells = cells
            .iter()
            .map(|cell| presentation::padded(cell, cell_width, false));
        cells.collect::<Vec<_>>().join(" | ")
    };
    window
        .header
        .iter()
        .map(|row| {
            Line::styled(
                format_row(row),
                Style::default().add_modifier(Modifier::BOLD),
            )
        })
        .chain(window.rows.iter().map(|row| Line::from(format_row(row))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn rich_review_reuses_a_query_error_until_request_path_or_session_changes() {
        let mut cache = DocumentCache::default();
        let calls = Cell::new(0);
        let query = |_| {
            calls.set(calls.get() + 1);
            Err(helm_api::ApiError {
                kind: helm_api::ApiErrorKind::Ops,
                target: None,
                reason: "fixture unreadable".into(),
                action: None,
            })
        };
        let offsets = ViewerOffsets::default();

        for _ in 0..4 {
            let _ = cache.lines("/table.csv", ViewTarget::View, offsets, 80, 12, query);
        }
        assert_eq!(calls.get(), 1, "redraws must reuse a hard failure");
        let next_row = ViewerOffsets {
            domain: 1,
            ..offsets
        };
        let _ = cache.lines("/table.csv", ViewTarget::View, next_row, 80, 12, query);
        let _ = cache.lines("/new.csv", ViewTarget::View, next_row, 80, 12, query);
        cache.clear();
        let _ = cache.lines("/new.csv", ViewTarget::View, next_row, 80, 12, query);
        assert_eq!(calls.get(), 4, "a new request, path, or session retries");
    }

    #[test]
    fn rich_review_resumes_indexing_then_reuses_the_landed_table_window() {
        let mut cache = DocumentCache::default();
        let calls = Cell::new(0);
        let query = |_| {
            calls.set(calls.get() + 1);
            Ok(QueryResult::ViewerTableWindow(DocumentPreview::Ready(
                TableWindow {
                    delimiter: ',',
                    row_offset: 40_000,
                    column_offset: 0,
                    header: None,
                    rows: if calls.get() == 1 {
                        Vec::new()
                    } else {
                        vec![vec!["landed".into()]]
                    },
                    total_columns: 1,
                    indexed_rows: 50_000,
                    exhausted: false,
                },
            )))
        };
        let offsets = ViewerOffsets {
            domain: 40_000,
            ..ViewerOffsets::default()
        };
        for _ in 0..4 {
            let _ = cache.lines("/table.csv", ViewTarget::QuickView, offsets, 80, 12, query);
        }
        assert_eq!(calls.get(), 2);
    }
}
