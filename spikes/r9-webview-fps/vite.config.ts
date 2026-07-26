import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  // Tauri serves `dist/` from disk via `frontendDist`; relative asset paths
  // are required or the webview resolves them against the wrong root.
  base: "./",
  build: {
    target: "es2022",
    minify: "esbuild",
    // A sourcemap would change what the JIT sees; the spike measures the
    // shipping shape, so it builds like production.
    sourcemap: false,
  },
});
