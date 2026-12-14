import { invoke } from "@tauri-apps/api/core";
import { LogicalSize, getCurrentWindow } from "@tauri-apps/api/window";

export async function resizeWindow(w: number, h: number): Promise<void> {
  await getCurrentWindow().setSize(new LogicalSize(w, h));
}

export interface ReportState {
  active: boolean;
  item_count: number;
}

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

export const saveReport = (): Promise<boolean> =>
  invoke("save_report");

export const startDragging = (): Promise<void> =>
  getCurrentWindow().startDragging();

export const destroyWindow = (): Promise<void> =>
  getCurrentWindow().destroy();
