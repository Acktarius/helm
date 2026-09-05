import { invoke } from "@tauri-apps/api/core";
import type { ClipboardNative, NativeRead } from "./controller";
/** File lists always use the native bridge, including native text ownership. */
export const clipboardNative: ClipboardNative = {
  write: payload => invoke("clipboard_write", {payload}),
  read: () => invoke<NativeRead>("clipboard_read"),
  finish: (lease,job) => invoke("clipboard_finish", {lease,job}),
  reconcile: () => invoke("clipboard_reconcile"),
};
