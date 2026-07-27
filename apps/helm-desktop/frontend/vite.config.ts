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
  // A fixed port so the acceptance run and `tauri dev` cannot disagree about
  // where the dev server is.
  server: { port: 5183, strictPort: true },
});
