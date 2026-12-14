import { invoke } from "@tauri-apps/api/core";

export interface ReportState {
  active: boolean;
  item_count: number;
}
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
export interface CapturePreview {
  width: number;
  height: number;
  image_base64: string;
}
export type WidgetStatus = {
  ready: boolean;
  active: boolean;
  item_count: number;
  busy: boolean;
  menu_open: boolean;
};
export type WidgetSnapshot = WidgetStatus & { revision: number };
export type PanelKind =
  "idle_menu" | "active_menu" | "form" | "success" | "error";

export const getReportState = (): Promise<ReportState> =>
  invoke("get_report_state");
export const startReport = (): Promise<ReportState> => invoke("start_report");
export const cancelReport = (): Promise<void> => invoke("cancel_report");
// Returns the final cropped PNG as base64, or null if the user cancelled.
export const captureScreenshot = (): Promise<string | null> =>
  invoke("capture_screenshot");
// Called exclusively by the capture-overlay window.
export const getCapturePreview = (): Promise<CapturePreview> =>
  invoke("get_capture_preview");
export const finishCapture = (crop: Rect, marks: Rect[]): Promise<void> =>
  invoke("finish_capture", { crop, marks });
export const discardCapture = (): Promise<void> => invoke("discard_capture");
export const addItem = (
  title: string,
  text: string,
  imageBase64?: string,
): Promise<ReportState> =>
  invoke("add_item", { title, text, imageBase64: imageBase64 ?? null });
export const saveReport = (): Promise<boolean> => invoke("save_report");

export const widgetSnapshot = (): Promise<WidgetSnapshot> =>
  invoke("widget_snapshot");
export const publishWidget = (status: WidgetStatus): Promise<void> =>
  invoke("publish_widget", { status });
export const widgetToggle = (): Promise<void> => invoke("widget_toggle");
export const showPanel = (kind: PanelKind): Promise<void> =>
  invoke("show_panel", { kind });
export const hidePanel = (): Promise<void> => invoke("hide_panel");
export const quitShell = (): Promise<void> => invoke("quit_shell");
