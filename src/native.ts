import { invoke } from "@tauri-apps/api/core";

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
  draft_count: number;
  findings: CommittedFinding[];
  draft_input: FindingInput | null;
}

export interface WorkspaceSnapshot {
  projects: Project[];
  sessions: Session[];
  capture: CaptureState | null;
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
