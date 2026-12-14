import { invoke } from "@tauri-apps/api/core";
import { LogicalSize, getCurrentWindow } from "@tauri-apps/api/window";

export async function resizeWindow(w: number, h: number): Promise<void> {
  await getCurrentWindow().setSize(new LogicalSize(w, h));
}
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
export const getReportState = (): Promise<ReportState> =>
  invoke("get_report_state");
export const startReport = (): Promise<ReportState> => invoke("start_report");
export const cancelReport = (): Promise<void> => invoke("cancel_report");
export const captureScreenshot = (): Promise<CapturePreview> =>
  invoke("capture_screenshot");
export const finishCapture = (crop: Rect, marks: Rect[]): Promise<string> =>
  invoke("finish_capture", { crop, marks });
export const discardCapture = (): Promise<void> => invoke("discard_capture");
export const setCaptureFullscreen = (value: boolean): Promise<void> =>
  getCurrentWindow().setFullscreen(value);
export const addItem = (
  title: string,
  text: string,
  imageBase64?: string,
): Promise<ReportState> =>
  invoke("add_item", { title, text, imageBase64: imageBase64 ?? null });
export const saveReport = (): Promise<boolean> => invoke("save_report");
export const destroyWindow = (): Promise<void> => getCurrentWindow().destroy();
export const anchorWindow = (): Promise<[number, number]> =>
  invoke("anchor_window");
export const readWindowPosition = (): Promise<[number, number]> =>
  invoke("read_window_position");

export async function verifyAnchor(): Promise<void> {
  const [x, y] = await anchorWindow();
  // Read back once to log any compositor override (panels, docks, etc.).
  // The WM is the authority on final placement — we request, not enforce.
  const actual = await readWindowPosition();
  if (Math.abs(actual[0] - x) > 2 || Math.abs(actual[1] - y) > 2) {
    console.warn(
      `FaultQuill: anchor requested ${x},${y}; compositor placed ${actual[0]},${actual[1]}`,
    );
  }
}
