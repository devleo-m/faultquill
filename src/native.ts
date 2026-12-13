import { invoke } from "@tauri-apps/api/core";
import {
  getCurrentWindow,
  type CloseRequestedEvent,
} from "@tauri-apps/api/window";

export interface RuntimeInfo {
  version: string;
  platform: string;
  architecture: string;
}

export interface Project {
  id: string;
  name: string;
  output_root: string;
}

export interface Session {
  schema_version: number;
  id: string;
  project_id: string;
  title: string;
  status: "active" | "finalized";
  created_at_unix: number;
  updated_at_unix: number;
}

export interface FindingInput {
  description: string;
  expected: string;
  category: string;
  severity: string;
}

export interface CommittedFinding {
  id: string;
  input: FindingInput;
  evidence_count: number;
  created_at_unix: number;
}
export interface CaptureState {
  draft_id: string | null;
  draft_count: number;
  findings_count: number;
  findings: CommittedFinding[];
  draft_input: FindingInput | null;
}

export interface WorkspaceSnapshot {
  projects: Project[];
  sessions: Session[];
  capture: CaptureState | null;
  project_issues: { project_id: string; message: string }[];
  recovery_notes: string[];
}

export function getRuntimeInfo(): Promise<RuntimeInfo> {
  return invoke<RuntimeInfo>("runtime_info");
}

export function getWorkspace(): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("get_workspace");
}

export function createProject(name: string): Promise<WorkspaceSnapshot | null> {
  return invoke<WorkspaceSnapshot | null>("create_project", { name });
}

export function startSession(
  projectId: string,
  title: string,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("start_session", { projectId, title });
}

export function finalizeSession(sessionId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("finalize_session", { sessionId });
}

export function minimizeWindow(): Promise<void> {
  return invoke<void>("minimize_window");
}

export function captureEvidence(
  sessionId: string,
): Promise<WorkspaceSnapshot | null> {
  return invoke<WorkspaceSnapshot | null>("capture_evidence", { sessionId });
}

export function saveFinding(
  sessionId: string,
  input: FindingInput,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("save_finding", { sessionId, input });
}

export function discardDraft(sessionId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("discard_draft", { sessionId });
}

export function saveDraftText(
  sessionId: string,
  draftId: string,
  input: FindingInput,
): Promise<void> {
  return invoke<void>("save_draft_text", { sessionId, draftId, input });
}

export function cancelCapture(): Promise<boolean> {
  return invoke<boolean>("cancel_capture");
}

export function watchWindowClose(
  handler: (event: CloseRequestedEvent) => void | Promise<void>,
): Promise<() => void> {
  return getCurrentWindow().onCloseRequested(handler);
}

export function updateFinding(
  sessionId: string,
  findingId: string,
  input: FindingInput,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("update_finding", {
    sessionId,
    findingId,
    input,
  });
}
export function deleteFinding(
  sessionId: string,
  findingId: string,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("delete_finding", { sessionId, findingId });
}
