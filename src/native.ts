import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export interface ReportState {
  active: boolean;
  item_count: number;
}

// Resizes via Rust command so the window right-edge stays anchored.
// (plain setSize anchors to the top-left, pushing the menu off-screen)
export const resizeWidget = (w: number, h: number): Promise<void> =>
  invoke("resize_widget", { width: w, height: h });

export const getReportState = (): Promise<ReportState> =>
  invoke("get_report_state");

export const startReport = (): Promise<ReportState> =>
  invoke("start_report");

export const cancelReport = (): Promise<void> =>
  invoke("cancel_report");

export const captureScreenshot = (): Promise<string | null> =>
  invoke("capture_screenshot", { window: getCurrentWindow() });

export const addItem = (
  title: string,
  text: string,
  imageBase64?: string
): Promise<ReportState> =>
  invoke("add_item", {
    title,
    text,
    imageBase64: imageBase64 ?? null,
  });

// Date is formatted here (not in Rust) so it reflects the user's local timezone.
function localDateString(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export const saveReport = (): Promise<boolean> =>
  invoke("save_report", { date: localDateString() });

export const startDragging = (): Promise<void> =>
  getCurrentWindow().startDragging();

export const destroyWindow = (): Promise<void> =>
  getCurrentWindow().destroy();
