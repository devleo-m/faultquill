import { invoke } from "@tauri-apps/api/core";
import type { Session, CommittedFinding } from "./native";
export interface Review {
  session: Session;
  project_name: string;
  findings: CommittedFinding[];
  draft_count: number;
  draft_id: string | null;
  report_current: boolean;
  report_warning: string | null;
}
export function reviewSession(
  projectId: string,
  sessionId: string,
): Promise<Review> {
  return invoke<Review>("review_session", { projectId, sessionId });
}
export function regenerateReport(
  projectId: string,
  sessionId: string,
): Promise<Review> {
  return invoke<Review>("regenerate_report", { projectId, sessionId });
}
export function openSessionFolder(
  projectId: string,
  sessionId: string,
): Promise<void> {
  return invoke<void>("open_session_folder", { projectId, sessionId });
}
export function evidencePreview(
  projectId: string,
  sessionId: string,
  findingId: string | null,
  draftId: string | null,
  index: number,
): Promise<number[]> {
  return invoke<number[]>("evidence_preview", {
    projectId,
    sessionId,
    findingId,
    draftId,
    index,
  });
}
