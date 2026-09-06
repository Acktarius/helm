/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  // Tauri serves the built assets from disk via `frontendDist`; relative
  // paths are required or the webview resolves them against the wrong root.
  base: "./",
  build: {
    target: "es2022",
    minify: "esbuild",
    // Built like production on purpose: the acceptance run measures frame
    // times, and a sourcemap changes what the JIT sees.
    sourcemap: false,
  },
  test: {
    // `node`, not `jsdom`. The panel's windowing contract — what crosses the
    // IPC boundary, and where the cursor is — is arithmetic, and it is
    // deliberately written as pure functions so it can be tested without a
    // DOM. Pulling in jsdom would let a future test quietly start asserting
    // against a simulated browser instead, which is a slower and much weaker
    // check than the one these tests make.
    environment: "node",
    include: ["src/**/*.test.ts", "e2e/**/*.test.ts"],
  },
});
