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
export const captureScreenshot = (): Promise<string | null> =>
  invoke("capture_screenshot");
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
// focus=true when triggered by explicit click; false for hover.
export const widgetOpen = (focus: boolean): Promise<void> =>
  invoke("widget_open", { focus });
// focus defaults to true for form kinds, false otherwise.
export const showPanel = (
  kind: PanelKind,
  focus = kind === "form",
): Promise<void> => invoke("show_panel", { kind, focus });
export const hidePanel = (): Promise<void> => invoke("hide_panel");
// Native hover presence for the widget/panel. The caller allows a short gap crossing.
export const pointerInMenu = (): Promise<boolean> => invoke("pointer_in_menu");
export const quitShell = (): Promise<void> => invoke("quit_shell");
