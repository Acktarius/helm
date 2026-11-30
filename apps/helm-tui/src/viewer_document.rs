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

fn kind(path: &str) -> Option<&'static str> {
    match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "md" | "markdown" => Some("markdown"),
        "csv" | "tsv" => Some("table"),
        _ => None,
    }
}

#[derive(Default)]
pub(crate) struct DocumentCache {
    answer: Option<(String, Query, QueryResult)>,
}

impl DocumentCache {
    pub(crate) fn clear(&mut self) {
        self.answer = None;
    }

    pub(crate) fn lines(
        &mut self,
        path: &str,
        target: ViewTarget,
        offsets: ViewerOffsets,
        width: u16,
        rows: u16,
        query: impl FnOnce(Query) -> Result<QueryResult, helm_api::ApiError>,
    ) -> Option<Vec<Line<'static>>> {
        let request = match kind(path)? {
            "markdown" => Query::ViewerDocumentPreview {
                target,
                kind: ViewerDocumentKind::Markdown,
            },
            _ => Query::ViewerTableWindow {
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
            self.answer = Some((path.into(), request.clone(), query(request).ok()?));
        }
        let (_, _, answer) = self.answer.as_ref()?;
        let lines = match answer {
            QueryResult::ViewerDocumentPreview(ViewerDocumentPreview::Markdown(
                DocumentPreview::Ready(markdown),
            )) => markdown_lines(
                &markdown.blocks,
                offsets,
                usize::from(width),
                usize::from(rows),
            ),
            QueryResult::ViewerTableWindow(DocumentPreview::Ready(window)) => {
                if !window.exhausted && window.rows.is_empty() {
                    self.clear();
                    return Some(vec![Line::from("Indexing table...")]);
                }
                table_lines(window, usize::from(width))
            }
            _ => return None,
        };
        Some(lines)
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
