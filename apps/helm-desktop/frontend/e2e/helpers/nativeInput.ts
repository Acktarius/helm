import {execFile} from "node:child_process";
import {promisify} from "node:util";
import {fileURLToPath} from "node:url";
const run = promisify(execFile);
let pid: number | undefined;
let dragging = false;
export function registerNativeInputProcess(value: number | undefined): void { pid = value; }
export async function nativeKeyInput(input: {
  key: string;
  shiftKey?: boolean;
  ctrlKey?: boolean;
}): Promise<void> {
  await nativeDragInput({phase: "key", ...input});
}

export async function nativeDragInput(input: Record<string, unknown>): Promise<void> {
  if (process.platform !== "linux" || !process.env.DISPLAY || pid == null)
    throw new Error("Native drag tests require the running Linux/X11 Helm fixture and DISPLAY");
  if (input.phase === "begin") dragging = true;
  await run("/usr/bin/python3", [fileURLToPath(new URL("./nativePointer.py", import.meta.url)), JSON.stringify({pid, ...input})]);
  if (input.phase === "drop" || input.phase === "end") dragging = false;
}
export async function releaseNativeDragInput(): Promise<void> {
  if (dragging) await nativeDragInput({phase: "end"});
}
