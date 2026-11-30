import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import type { MarkdownNode, TableWindow } from "../generated/api";
import type { FilePreviewController } from "./filePreview";
import { PdfPreview } from "./PdfPreview";
import { readRichTable, TABLE_COLUMNS, type RichKind } from "./richPreview";

function Markdown({ node }: { node: MarkdownNode }): JSX.Element {
  const children = () => <For each={node.children ?? []}>{(child) => <Markdown node={child} />}</For>;
  switch (node.kind) {
    case "heading": return <Dynamic component={headings[node.level - 1] ?? "h6"}>{children()}</Dynamic>;
    case "paragraph": return <p>{children()}</p>;
    case "block-quote": return <blockquote>{children()}</blockquote>;
    case "list": return node.start == null
      ? <ul>{children()}</ul>
      : <ol start={node.start}>{children()}</ol>;
    case "list-item": return <li>{children()}</li>;
    case "code-block": return <pre><code>{children()}</code></pre>;
    case "table": {
      const [head, ...rows] = node.children ?? [];
      const header = head?.kind === "table-head";
      return <table>
        <Show when={header}><thead><tr><For each={head?.children ?? []}>
          {(cell, index) => <th style={{ "text-align": alignment(node.alignments[index()]) }}><Markdown node={cell} /></th>}
        </For></tr></thead></Show>
        <tbody><For each={header ? rows : node.children ?? []}>{(row) =>
          <tr><For each={row.children ?? []}>{(cell, index) =>
            <td style={{ "text-align": alignment(node.alignments[index()]) }}><Markdown node={cell} /></td>
          }</For></tr>
        }</For></tbody>
      </table>;
    }
    case "table-head": case "table-row": case "table-cell": return children();
    case "emphasis": return <em>{children()}</em>;
    case "strong": return <strong>{children()}</strong>;
    case "strikethrough": return <s>{children()}</s>;
    case "link": return <span class="file-preview__link" title={node.url ?? undefined}>{children()}</span>;
    case "text": return node.text;
    case "code": return <code>{node.text}</code>;
    case "break": return <br />;
    case "rule": return <hr />;
  }
}

const headings = ["h1", "h2", "h3", "h4", "h5", "h6"] as const;
function alignment(value: string | undefined): "left" | "center" | "right" {
  return value === "center" || value === "right" ? value : "left";
}

interface RichPreviewProps {
  kind: RichKind;
  path: string | null;
  controller: FilePreviewController;
  prefix: string;
  focusable?: boolean;
  fallback: (message: string | null) => void;
}

export function RichPreview(props: RichPreviewProps) {
  if (props.kind === "pdf") {
    return <Show when={props.path} keyed>{(_path) => <PdfPreview controller={props.controller}
      prefix={props.prefix} focusable={props.focusable} fallback={props.fallback} />}</Show>;
  }
  return <TextDocumentPreview {...props} />;
}

function TextDocumentPreview(props: RichPreviewProps) {
  const { query, source } = props.controller;
  const [rows, setRows] = createSignal<TableWindow>();
  const [blocks, setBlocks] = createSignal<MarkdownNode[]>();
  const [tablePosition, setTablePosition] = createSignal({ row: 0, col: 0 });
  const [pending, setPending] = createSignal(true);

  createEffect(() => {
    const kind = props.kind;
    const position = kind === "table" ? tablePosition() : undefined;
    let cancelled = false;
    onCleanup(() => {
      cancelled = true;
    });
    setPending(true);
    const failed = (error: unknown) => {
      if (!cancelled) props.fallback(error instanceof Error ? error.message : String(error));
    };
    async function load() {
      if (position) {
        const result = await readRichTable(query, source, position.row, position.col, () => !cancelled);
        if (cancelled || !result) return;
        if (result.status === "raw-text") props.fallback(`Table preview unavailable (${result.value})`);
        else setRows(result.value);
      } else if (kind === "markdown") {
        const result = await query({ ViewerDocumentPreview: { target: source, kind } });
        if (cancelled) return;
        if (!("ViewerDocumentPreview" in result) || result.ViewerDocumentPreview.kind !== "markdown") {
          throw new Error("Expected a Markdown preview");
        }
        const preview = result.ViewerDocumentPreview.preview;
        if (preview.status === "raw-text") props.fallback(`Markdown preview unavailable (${preview.value})`);
        else setBlocks(preview.value.blocks);
      }
      setPending(false);
    }
    void load().catch(failed);
  });

  function goToRow(event: SubmitEvent) {
    event.preventDefault();
    const input = (event.currentTarget as HTMLFormElement).elements.namedItem("number") as HTMLInputElement;
    const value = input.valueAsNumber;
    if (!Number.isSafeInteger(value) || value < 1) return;
    setTablePosition({ row: value - 1, col: tablePosition().col });
  }

  return <>
    <Show when={props.kind === "table" && rows()}>
      {(table) => <div class="file-preview__toolbar" role="group" aria-label="Table navigation">
        <button type="button" class="file-preview__button" disabled={pending() || table().row_offset === 0}
          onClick={() => setTablePosition({ row: Math.max(0, table().row_offset - 64), col: table().column_offset })}>Previous rows</button>
        <button type="button" class="file-preview__button" disabled={pending() || table().exhausted}
          onClick={() => setTablePosition({ row: table().row_offset + table().rows.length, col: table().column_offset })}>Next rows</button>
        <button type="button" class="file-preview__button" disabled={pending() || table().column_offset === 0}
          onClick={() => setTablePosition({ row: table().row_offset, col: Math.max(0, table().column_offset - TABLE_COLUMNS) })}>Previous columns</button>
        <button type="button" class="file-preview__button" disabled={pending() || table().column_offset + TABLE_COLUMNS >= table().total_columns}
          onClick={() => setTablePosition({ row: table().row_offset, col: table().column_offset + TABLE_COLUMNS })}>Next columns</button>
        <form onSubmit={goToRow}>
          <label> Row <input name="number" type="number" min="1" step="1" required class="file-preview__input file-preview__input--line" /></label>
          <button type="submit" class="file-preview__button">Go</button>
        </form>
      </div>}
    </Show>
    <div class="file-preview__scroller file-preview__rich" data-testid={`${props.prefix}-scroller`}
      data-preview-body tabindex={props.focusable ? 0 : undefined} aria-busy={pending()}>
      <Show when={pending()}><p role="status">Loading preview...</p></Show>
      <Show when={blocks()}>
        {(nodes) => <article data-testid={`${props.prefix}-markdown`}><For each={nodes()}>{(node) => <Markdown node={node} />}</For></article>}
      </Show>
      <Show when={rows()?.rows.length === 0}><p>No rows in this window.</p></Show>
      <Show when={rows()}>
        {(table) => <table data-testid={`${props.prefix}-table`}>
          <Show when={table().header}>{(header) => <thead><tr><For each={header()}>{(cell) => <th>{cell}</th>}</For></tr></thead>}</Show>
          <tbody><For each={table().rows}>{(row) => <tr><For each={row}>{(cell) => <td>{cell}</td>}</For></tr>}</For></tbody>
        </table>}
      </Show>
    </div>
  </>;
}
