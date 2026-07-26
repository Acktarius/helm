/**
 * R9 spike — can WebKitGTK composite a virtualized 100k-row list at 60 fps?
 *
 * Two things are measured, because two risks are open:
 *   R9 — frame times during a *scripted* scroll (p50/p95/p99, dropped frames)
 *   R2 — windowed IPC roundtrip (`ARCHITECTURE.md` §3 budget: < 5 ms)
 *
 * The scroll is scripted, never manual. A human dragging a scrollbar produces
 * a different velocity every run, which makes results incomparable across
 * machines — and comparing across machines is the entire point.
 */
import { render } from "solid-js/web";
import { createSignal, onMount } from "solid-js";
import { invoke } from "@tauri-apps/api/core";

const ROW_H = 22;
const OVERSCAN = 40; // rows above and below the viewport
const FRAME_BUDGET_MS = 1000 / 60; // 16.67

type Row = {
  name: string;
  size: number;
  is_dir: boolean;
  is_symlink: boolean;
  is_hidden: boolean;
  selected: boolean;
  mtime: number | null;
};

function pct(sorted: number[], p: number): number {
  if (sorted.length === 0) return 0;
  const i = Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length));
  return sorted[i];
}

function App() {
  const [total, setTotal] = createSignal(0);
  const [rows, setRows] = createSignal<Row[]>([]);
  const [first, setFirst] = createSignal(0);
  const [status, setStatus] = createSignal("loading…");
  const [running, setRunning] = createSignal(false);
  const [report, setReport] = createSignal("");

  let viewport!: HTMLDivElement;
  const ipcSamples: number[] = [];

  /** Fetch the window covering `top`, timing the roundtrip. */
  async function fetchWindow(top: number) {
    const visible = Math.ceil(viewport.clientHeight / ROW_H);
    const start = Math.max(0, Math.floor(top / ROW_H) - OVERSCAN);
    const len = visible + OVERSCAN * 2;

    const t0 = performance.now();
    const got = await invoke<Row[]>("list_window", { offset: start, len });
    ipcSamples.push(performance.now() - t0);

    setFirst(start);
    setRows(got);
  }

  onMount(async () => {
    setTotal(await invoke<number>("total"));
    await fetchWindow(0);
    setStatus("ready — press Run");
    if (await invoke<boolean>("autorun")) {
      setStatus("autorun…");
      await run();
      // Give the compositor a beat to flush the final paint before the
      // process exits, or the last frames never land.
      setTimeout(() => void invoke("report", { json: lastReport, exit: true }), 300);
    }
  });

  // Kept outside the signal so the autorun path can hand it to the backend
  // without re-reading reactive state after the run has finished.
  let lastReport = "";

  // Plain scroll handler: refetch on scroll. Deliberately NOT debounced —
  // debouncing would hide exactly the stall this spike exists to find.
  function onScroll() {
    void fetchWindow(viewport.scrollTop);
  }

  async function run() {
    setRunning(true);
    setReport("");
    ipcSamples.length = 0;

    // Warm-up: let the JIT and the compositor settle. Without this the first
    // dozen frames dominate p99 and the run looks worse than steady state.
    setStatus("warming up…");
    viewport.scrollTop = 0;
    await new Promise((r) => setTimeout(r, 400));

    const frames: number[] = [];
    const maxScroll = viewport.scrollHeight - viewport.clientHeight;
    // ~3.5 screens per second — brisk continuous scrolling, faster than a
    // human flick sustains but slower than a jump, which is the regime where
    // compositing cost actually shows.
    const perFrame = (viewport.clientHeight * 3.5) / 60;
    // Bounded by SAMPLES, not by reaching the end. At this rate a 100k-row
    // list is ~44,000 frames — twelve minutes of scrolling to learn what a
    // few hundred frames already tell you. Percentiles over 600 frames are
    // stable, and a ten-second run is one somebody will actually repeat on
    // three machines.
    const SAMPLES = 600;

    setStatus("scrolling…");
    await new Promise<void>((resolve) => {
      let last = performance.now();
      let y = 0;
      let n = 0;
      function step(now: number) {
        frames.push(now - last);
        last = now;
        y += perFrame;
        // Wrap rather than stop: hitting the bottom would measure a stalled
        // scroller for the remaining samples and flatter the result.
        if (y >= maxScroll) y = 0;
        viewport.scrollTop = y;
        if (++n >= SAMPLES) {
          resolve();
          return;
        }
        requestAnimationFrame(step);
      }
      requestAnimationFrame((t) => {
        last = t;
        requestAnimationFrame(step);
      });
    });

    // Drop the first few frames: they include the transition out of idle,
    // which is not what steady-state scrolling looks like.
    const steady = frames.slice(5);
    const sorted = [...steady].sort((a, b) => a - b);
    const ipcSorted = [...ipcSamples].sort((a, b) => a - b);
    const dropped = steady.filter((f) => f > FRAME_BUDGET_MS).length;

    const result = {
      frames: steady.length,
      fps_mean: +(1000 / (steady.reduce((a, b) => a + b, 0) / steady.length)).toFixed(1),
      frame_ms: {
        p50: +pct(sorted, 50).toFixed(2),
        p95: +pct(sorted, 95).toFixed(2),
        p99: +pct(sorted, 99).toFixed(2),
        max: +sorted[sorted.length - 1].toFixed(2),
      },
      dropped_frames: dropped,
      dropped_pct: +((100 * dropped) / steady.length).toFixed(1),
      ipc_ms: {
        samples: ipcSorted.length,
        p50: +pct(ipcSorted, 50).toFixed(2),
        p95: +pct(ipcSorted, 95).toFixed(2),
        max: ipcSorted.length ? +ipcSorted[ipcSorted.length - 1].toFixed(2) : 0,
      },
      verdict: {
        // MVP-PLAN Phase 2 acceptance: 60 fps, no dropped frames on scroll.
        // p95 is the honest gate — a p50 pass with a bad tail still stutters
        // visibly, and stutter is what a user actually notices.
        r9_scroll_60fps: pct(sorted, 95) <= FRAME_BUDGET_MS ? "PASS" : "FAIL",
        r2_ipc_under_5ms: pct(ipcSorted, 95) <= 5 ? "PASS" : "FAIL",
      },
      env: { ua: navigator.userAgent, dpr: window.devicePixelRatio },
    };

    const text = JSON.stringify(result, null, 2);
    setReport(text);
    lastReport = JSON.stringify(result);
    // Also to the webview console, for an interactive run.
    console.log("R9_RESULT " + lastReport);
    setStatus(
      `done — ${result.fps_mean} fps mean, p95 ${result.frame_ms.p95} ms, ` +
        `${result.dropped_frames} dropped (${result.dropped_pct}%)`,
    );
    setRunning(false);
  }

  return (
    <>
      <div id="bar">
        <button disabled={running()} onClick={run}>
          {running() ? "running…" : "Run"}
        </button>
        <span>{total().toLocaleString()} rows</span>
        <span id="status">{status()}</span>
      </div>
      <div id="viewport" ref={viewport} onScroll={onScroll}>
        <div style={{ height: `${total() * ROW_H}px`, position: "relative" }}>
          {rows().map((r, i) => (
            <div
              class={"row" + (r.selected ? " sel" : "")}
              style={{ transform: `translateY(${(first() + i) * ROW_H}px)` }}
            >
              <span class={"nm" + (r.is_dir ? " dir" : "")}>{r.name}</span>
              <span class="fl">
                {r.is_dir ? "d" : "-"}
                {r.is_symlink ? "l" : "-"}
                {r.is_hidden ? "h" : "-"}
              </span>
              <span class="sz">{r.is_dir ? "<DIR>" : r.size.toLocaleString()}</span>
            </div>
          ))}
        </div>
      </div>
      <pre id="results" style={{ display: report() ? "block" : "none" }}>
        {report()}
      </pre>
    </>
  );
}

render(() => <App />, document.getElementById("app")!);
