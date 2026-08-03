/**
 * Shell overlay dismissal — always go through `HTMLDialogElement.close()`.
 *
 * Unmounting via `<Show>` alone skips the dialog's focus-restore path (D8 /
 * same pattern as `IntroOverlay`). Esc (native cancel→close), Cancel, and
 * successful confirm all call this; the dialog's `onClose` listener is what
 * notifies the parent to clear the open signal.
 */
export function closeShellDialog(dialog: HTMLDialogElement | undefined | null): void {
  dialog?.close();
}
