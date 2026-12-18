## 1. Desktop
- [x] 1.1 Combine catalogue views, group machines and show share actions.
- [x] 1.2 Implement address entry, Locations and adaptive setup.
- [x] 1.3 Match the saved location manager and wire the invoking pane.

## 2. Verification
- [x] 2.1 Update documentation and verify the desktop flows and builds.
- [x] 2.2 Obtain Gemini Neon review and resolve findings.
- [x] 2.3 Build and exercise the Windows release and record the product loop.

## Evidence

- The desktop production build passed. The focused Vitest run passed 531 tests across 57 files.
- The eight workspace_network_browser integration tests drove helm-cli against local fixtures. They checked navigation, bounded search, separate share listings, ambiguous mounts and refusal of file commands on catalogue routes.
- Gemini Neon reviewed the working tree against the prototype. Follow-up fixes covered edited names, address matching, unsupported services, keyboard selection, Escape, startup and the theme cascade.
- Checked light and dark pane layouts with synthetic data. Production keeps the share filter, sign-in, refresh and supported protocol options. The prototype's sample data and scenario controls stay out of the app.
- The Linux WebKit suite was collected only. Live server authentication, OS mount prompts and other platforms were not exercised.
- Windows release product loop passed in isolated WebView2 profiles. Ran network-locations-webview2.mjs for the right pane and the same sequence with the pane targets reversed. Checked keyboard focus and Back, connection choices, sheet geometry, saving without connecting, startup persistence, editing, exact UNC search and cancelling or completing Forget. The open catalogue refreshed after each change.
