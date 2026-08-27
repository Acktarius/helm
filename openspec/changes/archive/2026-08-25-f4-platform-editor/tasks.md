## 1. Platform editor resolution

- [x] 1.1 Add failing `helm-platform` tests for precedence and Windows/macOS/Linux command shapes, then implement the typed resolved editor command and shell-free launcher.
- [x] 1.2 Update the injected core editor port and `file.edit` tests so explicit, environment, and platform fallback invocations remain observable and typed failures stay final.

## 2. Product surfaces and contracts

- [x] 2.1 Add a CLI fallback product test using a PATH-scoped platform-named recorder, then update the desktop Tools copy and focused frontend tests for automatic resolution.
- [x] 2.2 Update the shipped external-editor/settings documentation and examples, and trace keymap, palette, desktop, TUI, API, and CLI consumers for unchanged command compatibility.
- [x] 2.3 Preserve actionable unsupported-platform hints by naming `tools.editor` only when a settings store is attached, with core regression coverage for both contexts.

## 3. Product-loop acceptance

- [x] 3.1 Run the committed headless F4/editor loop through `forge e2e run`, proving an unconfigured local file launch reaches the host platform fallback with the exact OS path.
