import { invoke } from "@tauri-apps/api/core";

export type DesktopShellMenuTargetKind = "items" | "folder_background";

export type HelmDelegatedVerb = "cut" | "copy" | "paste" | "delete" | "rename";

export interface DesktopShellMenuRequest {
  target_kind: DesktopShellMenuTargetKind;
  paths: string[];
  client_x: number;
  client_y: number;
  exclude_rect?: [number, number, number, number];
  extended_verbs: boolean;
  dark_mode: boolean;
  keyboard: boolean;
}

export type DesktopShellMenuOutcome =
  | { kind: "cancelled" }
  | { kind: "invoked"; verb?: string }
  | { kind: "delegate_to_helm"; verb: HelmDelegatedVerb };

export interface ShellMenuCommandError {
  kind: "refused" | "unavailable" | "cancelled" | "timed_out" | "worker_crashed";
  after_invoke: boolean;
  message: string;
}

export async function isSystemShellMenuAvailable(): Promise<boolean> {
  try {
    return await invoke<boolean>("shell_menu_available");
  } catch {
    return false;
  }
}

export function showSystemShellMenu(
  request: DesktopShellMenuRequest,
): Promise<DesktopShellMenuOutcome> {
  return invoke<DesktopShellMenuOutcome>("show_system_shell_menu", { request });
}

export async function cancelSystemShellMenu(): Promise<void> {
  try {
    await invoke("cancel_system_shell_menu");
  } catch {
    // Ignore when no Tauri bridge or no active request exists.
  }
}
