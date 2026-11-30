import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import type { MarkdownNode, PdfPageSnapshot, PdfPreviewSnapshot, TableWindow, ViewPdfPageArgs } from "../generated/api";
import type { FilePreviewController } from "./filePreview";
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

function PdfCanvas(props: { page: PdfPageSnapshot }) {
  let canvas!: HTMLCanvasElement;
  createEffect(() => {
    const page = props.page;
    canvas.width = page.width;
    canvas.height = page.height;
    const image = new Image();
    image.onload = () => canvas.getContext("2d")?.drawImage(image, 0, 0);
    image.src = "data:image/png;base64," + page.png_base64;
    onCleanup(() => { image.onload = null; });
  });
  return <canvas ref={canvas} role="img" aria-label={`PDF page ${props.page.page} of ${props.page.page_count}`} />;
}

export function RichPreview(props: {
  kind: RichKind;
  controller: FilePreviewController;
  prefix: string;
  focusable?: boolean;
  fallback: (message: string | null) => void;
}) {
  const { query, source } = props.controller;
  const [rows, setRows] = createSignal<TableWindow>();
  const [blocks, setBlocks] = createSignal<MarkdownNode[]>();
  const [pdf, setPdf] = createSignal<PdfPreviewSnapshot>();
  const [tablePosition, setTablePosition] = createSignal({ row: 0, col: 0 });
  const [pageAction, setPageAction] = createSignal<ViewPdfPageArgs>();
  const [pending, setPending] = createSignal(true);

  createEffect(() => {
    const kind = props.kind;
    const position = kind === "table" ? tablePosition() : undefined;
    const action = kind === "pdf" ? pageAction() : undefined;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    onCleanup(() => {
      cancelled = true;
      clearTimeout(timer);
    });
    setPending(true);
    const failed = (error: unknown) => {
      if (!cancelled) props.fallback(error instanceof Error ? error.message : String(error));
    };
    async function readPdf() {
      const result = await query({ ViewerDocumentPreview: { target: source, kind: "pdf" } });
      if (cancelled) return;
      if (!("ViewerDocumentPreview" in result) || result.ViewerDocumentPreview.kind !== "pdf") {
        throw new Error("Expected a PDF preview");
      }
      const preview = result.ViewerDocumentPreview.preview;
      setPdf(preview);
      if (preview.state === "loading") timer = setTimeout(() => void readPdf().catch(failed), 80);
      else if (preview.state === "fallback") props.fallback(`PDF preview unavailable (${preview.reason})`);
      else setPending(false);
    }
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
      } else {
        if (action) await props.controller.navigatePdf(action);
        if (!cancelled) await readPdf();
        return;
      }
      setPending(false);
    }
    void load().catch(failed);
  });

  function goTo(event: SubmitEvent, unit: "row" | "page") {
    event.preventDefault();
    const input = (event.currentTarget as HTMLFormElement).elements.namedItem("number") as HTMLInputElement;
    const value = input.valueAsNumber;
    if (!Number.isSafeInteger(value) || value < 1) return;
    if (unit === "page") setPageAction({ action: "goto", page: value });
    else setTablePosition({ row: value - 1, col: tablePosition().col });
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
        <form onSubmit={(event) => goTo(event, "row")}>
          <label> Row <input name="number" type="number" min="1" step="1" required class="file-preview__input file-preview__input--line" /></label>
          <button type="submit" class="file-preview__button">Go</button>
        </form>
      </div>}
    </Show>
    <Show when={pdf()?.state === "ready" && (pdf() as Extract<PdfPreviewSnapshot, { state: "ready" }>).snapshot}>
      {(page) => <div class="file-preview__toolbar" role="group" aria-label="PDF page navigation">
        <button type="button" class="file-preview__button" disabled={pending() || page().page <= 1}
          onClick={() => setPageAction({ action: "previous" })}>Previous page</button>
        <span>Page {page().page} of {page().page_count}</span>
        <button type="button" class="file-preview__button" disabled={pending() || page().page >= page().page_count}
          onClick={() => setPageAction({ action: "next" })}>Next page</button>
        <form onSubmit={(event) => goTo(event, "page")}>
          <label> Page <input name="number" type="number" min="1" max={page().page_count} step="1" required class="file-preview__input file-preview__input--line" /></label>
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
      <Show when={pdf()?.state === "ready" && (pdf() as Extract<PdfPreviewSnapshot, { state: "ready" }>).snapshot}>
        {(page) => <PdfCanvas page={page()} />}
      </Show>
    </div>
  </>;
}
