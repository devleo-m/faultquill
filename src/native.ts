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

export interface WorkspaceSnapshot {
  projects: Project[];
  sessions: Session[];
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
