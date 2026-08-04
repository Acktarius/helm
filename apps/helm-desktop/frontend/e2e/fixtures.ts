/**
 * Tauri-mode Playwright fixtures — attach to the real WebKitGTK webview via
 * `/tmp/helm-playwright.sock` (see `helm_desktop::SOCKET_PATH`).
 *
 * `devUrl` is intentionally empty: a non-empty value makes
 * `@srsholmes/tauri-playwright` navigate the *real* webview to the Vite URL,
 * which would leave the smoke testing Chromium-served HTML instead of the
 * packaged frontend.
 */
import { createTauriTest } from "@srsholmes/tauri-playwright";

import { HELM_PLAYWRIGHT_SOCKET } from "./helpers/socket.ts";

export const { test, expect } = createTauriTest({
  devUrl: "",
  mcpSocket: HELM_PLAYWRIGHT_SOCKET,
  startTimeout: 45,
});
