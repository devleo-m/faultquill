import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

export function shortcutStatus(): Promise<void> {
  return invoke<void>("shortcut_status");
}

export function listenCaptureShortcut(
  handler: () => void,
): Promise<() => void> {
  return getCurrentWebviewWindow().listen(
    "faultquill-capture-request",
    handler,
  );
}
